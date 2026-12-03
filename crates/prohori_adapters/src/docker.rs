//! `docker system df` inventory.
//!
//! Evidence reviewed 2026-11-29:
//! - <https://docs.docker.com/reference/cli/docker/system/df/>: "displays information regarding
//!   the amount of disk space used by the Docker daemon"; `--format json` prints JSON.
//!   The JSON field names are **not documented**, so parsing is lenient and every value is
//!   shown as Docker reports it.
//! - <https://docs.docker.com/reference/cli/docker/system/prune/>: what `docker system prune`
//!   removes; volumes only with `--volumes`.

use std::ffi::OsString;
use std::time::Duration;

use crate::run::{RunError, find_executable, run};

pub const DF_DOC: &str = "https://docs.docker.com/reference/cli/docker/system/df/";
pub const PRUNE_DOC: &str = "https://docs.docker.com/reference/cli/docker/system/prune/";
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(15);

/// The only arguments this adapter ever passes. Read-only.
const DF_ARGS: &[&str] = &["system", "df", "--format", "json"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageRow {
    /// e.g. "Images", "Containers", "Local Volumes", "Build Cache".
    pub kind: String,
    pub total: String,
    pub active: String,
    pub size: String,
    pub reclaimable: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiskUsage {
    pub docker_path: String,
    pub rows: Vec<UsageRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DockerError {
    /// No `docker` executable on PATH.
    NotInstalled,
    Timeout,
    /// The CLI ran but failed (for example, the daemon is not running).
    Failed(String),
    Unparseable(String),
}

impl std::fmt::Display for DockerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInstalled => write!(f, "The Docker CLI was not found on PATH."),
            Self::Timeout => write!(
                f,
                "Docker did not answer within {} seconds.",
                DEFAULT_TIMEOUT.as_secs()
            ),
            Self::Failed(s) => write!(f, "Docker reported an error: {s}"),
            Self::Unparseable(s) => write!(f, "Docker's output could not be read: {s}"),
        }
    }
}

/// Ask Docker how much disk space it uses. `env` is the process environment
/// (filtered to an allowlist before it reaches Docker).
pub fn disk_usage(env: &[(String, OsString)], timeout: Duration) -> Result<DiskUsage, DockerError> {
    let path_var = env
        .iter()
        .find(|(k, _)| k == "PATH")
        .map(|(_, v)| v.as_os_str());
    let docker = find_executable("docker", path_var).ok_or(DockerError::NotInstalled)?;
    let out = run(&docker, DF_ARGS, env, timeout).map_err(|e| match e {
        RunError::Timeout => DockerError::Timeout,
        RunError::Spawn(s) => DockerError::Failed(s),
    })?;
    if !out.success {
        let first = out
            .stderr
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("unknown error");
        return Err(DockerError::Failed(first.chars().take(300).collect()));
    }
    Ok(DiskUsage {
        docker_path: docker.to_string_lossy().into_owned(),
        rows: parse(&out.stdout)?,
    })
}

/// Accepts one JSON object per line, or a single JSON array of objects.
pub fn parse(stdout: &str) -> Result<Vec<UsageRow>, DockerError> {
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let values: Vec<serde_json::Value> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).map_err(|e| DockerError::Unparseable(e.to_string()))?
    } else {
        trimmed
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).map_err(|e| DockerError::Unparseable(e.to_string())))
            .collect::<Result<_, _>>()?
    };
    let field = |v: &serde_json::Value, keys: &[&str]| -> String {
        keys.iter()
            .find_map(|k| v.get(*k))
            .map(|x| match x {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .unwrap_or_else(|| "—".to_owned())
    };
    values
        .iter()
        .map(|v| {
            if !v.is_object() {
                return Err(DockerError::Unparseable("expected JSON objects".into()));
            }
            Ok(UsageRow {
                kind: field(v, &["Type", "type"]),
                total: field(v, &["TotalCount", "Total", "total"]),
                active: field(v, &["Active", "active"]),
                size: field(v, &["Size", "size"]),
                reclaimable: field(v, &["Reclaimable", "reclaimable"]),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"Active":"2","Reclaimable":"11.63MB (70%)","Size":"16.43MB","TotalCount":"5","Type":"Images"}
{"Active":"0","Reclaimable":"212B (100%)","Size":"212B","TotalCount":"2","Type":"Containers"}
{"Active":"1","Reclaimable":"0B (0%)","Size":"36B","TotalCount":"2","Type":"Local Volumes"}
{"Active":"0","Reclaimable":"1.2GB","Size":"1.2GB","TotalCount":"14","Type":"Build Cache"}
"#;

    #[test]
    fn parses_json_lines_and_arrays_leniently() {
        let rows = parse(SAMPLE).expect("parse");
        assert_eq!(rows.len(), 4);
        assert_eq!(
            rows[0],
            UsageRow {
                kind: "Images".into(),
                total: "5".into(),
                active: "2".into(),
                size: "16.43MB".into(),
                reclaimable: "11.63MB (70%)".into(),
            }
        );
        let arr = parse(r#"[{"Type":"Images","TotalCount":3}]"#).expect("array");
        assert_eq!((arr[0].total.as_str(), arr[0].size.as_str()), ("3", "—"));
        assert!(parse("").expect("empty").is_empty());
        assert!(matches!(
            parse("not json"),
            Err(DockerError::Unparseable(_))
        ));
        assert!(matches!(parse("[1,2]"), Err(DockerError::Unparseable(_))));
    }

    #[test]
    fn adapter_runs_one_fixed_read_only_command_without_a_shell() {
        let src = include_str!("docker.rs");
        let code = src.split("#[cfg(test)]").next().unwrap_or(src);
        assert_eq!(code.matches("run(&docker, DF_ARGS").count(), 1);
        assert!(DF_ARGS == ["system", "df", "--format", "json"]);
        for forbidden in [
            "prune", "rm", "rmi", "sh", "-c", "cmd.exe", "bash", "-f", "--force",
        ] {
            assert!(!DF_ARGS.contains(&forbidden), "{forbidden}");
        }
        let runner = include_str!("run.rs");
        assert!(!runner.contains("\"sh\"") && !runner.contains("\"-c\""));
    }

    #[cfg(unix)]
    mod fake_docker {
        use super::super::*;
        use super::SAMPLE;
        use std::os::unix::fs::PermissionsExt;

        fn env_with(dir: &std::path::Path) -> Vec<(String, OsString)> {
            vec![
                ("PATH".into(), dir.as_os_str().to_owned()),
                ("SECRET_TOKEN".into(), "must-not-leak".into()),
            ]
        }

        /// These tests write an executable and then run it. If another test
        /// thread forks while the file is still open for writing, the child
        /// briefly inherits that descriptor and exec fails with ETXTBSY ("Text
        /// file busy"). Running them one at a time removes that race.
        static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

        fn serial() -> std::sync::MutexGuard<'static, ()> {
            SERIAL.lock().unwrap_or_else(|e| e.into_inner())
        }

        fn script(dir: &std::path::Path, body: &str) {
            let p = dir.join("docker");
            std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).expect("write");
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        }

        #[test]
        fn reads_output_and_passes_fixed_args() {
            let _serial = serial();
            let t = tempfile::tempdir().expect("tempdir");
            script(
                t.path(),
                &format!(
                    // PATH holds only this directory, so the script uses shell built-ins.
                    "[ \"$*\" = \"system df --format json\" ] || exit 9\nprintf '%s' '{SAMPLE}'"
                ),
            );
            let u = disk_usage(&env_with(t.path()), DEFAULT_TIMEOUT).expect("usage");
            assert_eq!(u.rows.len(), 4);
            assert!(u.docker_path.ends_with("/docker"));
        }

        #[test]
        fn environment_is_allowlisted() {
            let _serial = serial();
            let t = tempfile::tempdir().expect("tempdir");
            script(
                t.path(),
                "[ -z \"$SECRET_TOKEN\" ] || { echo leaked >&2; exit 3; }\necho '{\"Type\":\"Images\"}'",
            );
            assert!(disk_usage(&env_with(t.path()), DEFAULT_TIMEOUT).is_ok());
        }

        #[test]
        fn daemon_errors_are_reported() {
            let _serial = serial();
            let t = tempfile::tempdir().expect("tempdir");
            script(
                t.path(),
                "echo 'Cannot connect to the Docker daemon at unix:///var/run/docker.sock.' >&2\nexit 1",
            );
            let e = disk_usage(&env_with(t.path()), DEFAULT_TIMEOUT).expect_err("fails");
            assert!(matches!(e, DockerError::Failed(ref s) if s.contains("Cannot connect")));
        }

        #[test]
        fn hung_cli_is_killed_after_timeout() {
            let _serial = serial();
            let t = tempfile::tempdir().expect("tempdir");
            script(t.path(), "while :; do :; done");
            let started = std::time::Instant::now();
            let e =
                disk_usage(&env_with(t.path()), Duration::from_millis(300)).expect_err("times out");
            assert_eq!(e, DockerError::Timeout);
            assert!(started.elapsed() < Duration::from_secs(5));
        }

        #[test]
        fn missing_or_relative_path_entries_mean_not_installed() {
            let _serial = serial();
            let t = tempfile::tempdir().expect("tempdir");
            assert_eq!(
                disk_usage(&env_with(t.path()), DEFAULT_TIMEOUT),
                Err(DockerError::NotInstalled)
            );
            script(t.path(), "echo '[]'");
            let rel = vec![("PATH".to_owned(), OsString::from("relative/dir"))];
            assert_eq!(
                disk_usage(&rel, DEFAULT_TIMEOUT),
                Err(DockerError::NotInstalled)
            );
        }
    }
}
