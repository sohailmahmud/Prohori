//! Is a tool running? Read-only process inspection.
//!
//! Linux: reads `/proc/<pid>/comm` and `/proc/<pid>/cmdline` (first two
//! arguments, to catch `node …/bin/claude`) for processes owned by the current
//! user. Environment blocks and other process memory are never read.
//! Other platforms: not implemented. Callers must treat `Unavailable` as a blocker.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProcessCheck {
    NotRunning,
    /// Matching process descriptions, e.g. `"claude (pid 103)"`.
    Running(Vec<String>),
    /// The check could not be performed; the reason is user-facing.
    Unavailable(String),
}

pub trait ProcessProbe: Send + Sync {
    /// Are any processes of the current user running with one of these
    /// executable names (case-insensitive)?
    fn check(&self, names: &[&str]) -> ProcessCheck;
}

/// The real probe for the running OS.
pub struct SystemProcessProbe;

impl ProcessProbe for SystemProcessProbe {
    fn check(&self, names: &[&str]) -> ProcessCheck {
        #[cfg(target_os = "linux")]
        {
            linux::check(std::path::Path::new("/proc"), names)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = names;
            ProcessCheck::Unavailable(
                "checking for running tools is not implemented on this platform yet".into(),
            )
        }
    }
}

/// A probe with a fixed answer, for tests.
pub struct FixedProcessProbe(pub ProcessCheck);

impl ProcessProbe for FixedProcessProbe {
    fn check(&self, _names: &[&str]) -> ProcessCheck {
        self.0.clone()
    }
}

#[cfg(target_os = "linux")]
pub(crate) mod linux {
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;

    use super::ProcessCheck;

    fn basename(s: &str) -> &str {
        s.rsplit('/').next().unwrap_or(s)
    }

    pub(crate) fn check(proc_root: &Path, names: &[&str]) -> ProcessCheck {
        let me = match std::fs::metadata(proc_root.join("self")) {
            Ok(m) => m.uid(),
            Err(e) => return ProcessCheck::Unavailable(format!("process list unavailable ({e})")),
        };
        let rd = match std::fs::read_dir(proc_root) {
            Ok(rd) => rd,
            Err(e) => return ProcessCheck::Unavailable(format!("process list unavailable ({e})")),
        };
        let wanted: Vec<String> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
        let mut found = Vec::new();
        for e in rd.flatten() {
            let name = e.file_name();
            let Some(pid) = name
                .to_str()
                .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
            else {
                continue;
            };
            let dir = e.path();
            if std::fs::metadata(&dir).map(|m| m.uid()).ok() != Some(me) {
                continue;
            }
            let comm = std::fs::read_to_string(dir.join("comm")).unwrap_or_default();
            let cmdline = std::fs::read(dir.join("cmdline")).unwrap_or_default();
            let args: Vec<String> = cmdline
                .split(|b| *b == 0)
                .take(2)
                .map(|a| String::from_utf8_lossy(a).into_owned())
                .collect();
            let candidates = std::iter::once(comm.trim().to_owned())
                .chain(args.iter().map(|a| basename(a).to_owned()));
            for c in candidates {
                if wanted.contains(&c.to_ascii_lowercase()) {
                    found.push(format!("{c} (pid {pid})"));
                    break;
                }
            }
        }
        if found.is_empty() {
            ProcessCheck::NotRunning
        } else {
            ProcessCheck::Running(found)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn fake_proc() -> tempfile::TempDir {
            let t = tempfile::tempdir().expect("tempdir");
            let p = t.path();
            std::os::unix::fs::symlink(".", p.join("self")).expect("self");
            let mk = |pid: &str, comm: &str, cmd: &[&str]| {
                std::fs::create_dir(p.join(pid)).expect("mkdir");
                std::fs::write(p.join(pid).join("comm"), format!("{comm}\n")).expect("comm");
                std::fs::write(p.join(pid).join("cmdline"), cmd.join("\0")).expect("cmd");
            };
            mk("10", "bash", &["/bin/bash"]);
            mk(
                "11",
                "node",
                &[
                    "node",
                    "/usr/lib/node_modules/@anthropic-ai/claude-code/bin/claude",
                    "--resume",
                ],
            );
            mk("12", "Cursor", &["/opt/Cursor/cursor"]);
            std::fs::create_dir(p.join("not-a-pid")).expect("mkdir");
            t
        }

        #[test]
        fn matches_comm_and_interpreter_scripts() {
            let t = fake_proc();
            assert_eq!(
                check(t.path(), &["claude"]),
                ProcessCheck::Running(vec!["claude (pid 11)".into()])
            );
            assert!(matches!(
                check(t.path(), &["cursor"]),
                ProcessCheck::Running(_)
            ));
            assert_eq!(check(t.path(), &["codex"]), ProcessCheck::NotRunning);
        }

        #[test]
        fn missing_proc_is_unavailable_not_safe() {
            let t = tempfile::tempdir().expect("tempdir");
            assert!(matches!(
                check(&t.path().join("nope"), &["claude"]),
                ProcessCheck::Unavailable(_)
            ));
        }
    }
}
