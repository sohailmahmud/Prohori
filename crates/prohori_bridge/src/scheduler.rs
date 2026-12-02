//! Read-only scheduler: periodic application detection and folder scans while
//! Prohori is open. It can only call read-only paths; a source guard below fails
//! the build if it references any file-changing subsystem by name.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::bail;
use prohori_discovery::DetectContext;

use crate::api::automation::ScheduleDto;
use crate::api::scan::ScanRequest;
use crate::engine::{self, Engine};

pub const ALLOWED_INTERVALS_HOURS: &[u32] = &[0, 6, 24, 168];
pub const MAX_SCAN_ROOTS: usize = 20;
const KEY_INTERVAL: &str = "schedule.detection_interval_hours";
const KEY_ROOTS: &str = "schedule.scan_roots";
const KEY_LAST: &str = "schedule.last_run_ms";
const HOUR_MS: i64 = 3_600_000;
/// How often the background thread checks whether a run is due.
pub const TICK: Duration = Duration::from_secs(60);

/// What one scheduled run did.
#[derive(Debug, PartialEq, Eq)]
pub struct ScheduledRun {
    pub discovery_run_id: i64,
    pub scans_completed: u32,
    pub scans_failed: u32,
}

impl Engine {
    pub fn schedule(&self) -> anyhow::Result<ScheduleDto> {
        let db = self.db()?;
        let hours: u32 = db
            .get_setting(KEY_INTERVAL)?
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let roots: Vec<String> = db
            .get_setting(KEY_ROOTS)?
            .map(|v| {
                v.lines()
                    .filter(|l| !l.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let last: Option<i64> = db.get_setting(KEY_LAST)?.and_then(|v| v.parse().ok());
        // Never run yet: due at the next check (`None`). Otherwise one interval after the last run.
        let next = if hours > 0 {
            last.map(|l| l + i64::from(hours) * HOUR_MS)
        } else {
            None
        };
        Ok(ScheduleDto {
            detection_interval_hours: hours,
            scan_roots: roots,
            last_run_ms: last,
            next_run_ms: next,
            allowed_intervals_hours: ALLOWED_INTERVALS_HOURS.to_vec(),
        })
    }

    pub fn set_schedule(&self, hours: u32, roots: Vec<String>) -> anyhow::Result<ScheduleDto> {
        if !ALLOWED_INTERVALS_HOURS.contains(&hours) {
            bail!("unsupported interval: {hours} hours");
        }
        let mut clean: Vec<String> = Vec::new();
        for r in roots {
            let r = r.trim().to_owned();
            if r.is_empty() || r.contains('\n') || !Path::new(&r).is_absolute() {
                bail!("scheduled folders must be absolute paths");
            }
            if !clean.contains(&r) {
                clean.push(r);
            }
        }
        if clean.len() > MAX_SCAN_ROOTS {
            bail!("at most {MAX_SCAN_ROOTS} scheduled folders");
        }
        {
            let db = self.db()?;
            db.set_setting(KEY_INTERVAL, &hours.to_string())?;
            db.set_setting(KEY_ROOTS, &clean.join("\n"))?;
        }
        self.schedule()
    }

    /// Run detection and the scheduled folder scans if the interval has elapsed.
    /// `ctx` is `None` in the app and synthetic in tests.
    pub fn run_scheduled_if_due(
        &self,
        now_ms: i64,
        ctx: Option<DetectContext>,
    ) -> anyhow::Result<Option<ScheduledRun>> {
        let s = self.schedule()?;
        if s.detection_interval_hours == 0 || s.next_run_ms.is_some_and(|n| now_ms < n) {
            return Ok(None);
        }
        // Record the attempt first so a failing run is not retried every tick.
        self.db()?.set_setting(KEY_LAST, &now_ms.to_string())?;

        let p = self.prepare_discovery(ctx)?;
        let discovery_run_id = p.run_id;
        self.run_discovery(p, |_| true);

        let (mut scans_completed, mut scans_failed) = (0, 0);
        for root in &s.scan_roots {
            let req = ScanRequest {
                root_path: root.clone(),
                concurrency: None,
                stay_on_filesystem: true,
                top_files: 50,
                top_dirs: 50,
            };
            match self.prepare_scan(&req) {
                Ok(p) => {
                    self.run_prepared(p, |_| true);
                    scans_completed += 1;
                }
                Err(_) => scans_failed += 1,
            }
        }
        Ok(Some(ScheduledRun {
            discovery_run_id,
            scans_completed,
            scans_failed,
        }))
    }
}

static STARTED: AtomicBool = AtomicBool::new(false);

/// Start the background ticker once per process. It only checks whether a
/// read-only run is due; it never does anything else.
pub fn start_once() {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("prohori-scheduler".into())
        .spawn(|| loop {
            std::thread::sleep(TICK);
            if let Ok(engine) = engine::get() {
                let _ = engine.run_scheduled_if_due(prohori_core::now_utc_ms(), None);
            }
        });
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use prohori_platform::process::{FixedProcessProbe, ProcessCheck};
    use prohori_platform::{Environment, TargetOs};

    use super::*;

    #[test]
    fn scheduler_source_cannot_reach_destructive_code() {
        let src = include_str!("scheduler.rs");
        let code = src
            .split("#[cfg(test)]")
            .next()
            .unwrap_or(src)
            .to_lowercase();
        for word in [
            "cleanup",
            "quarantine",
            "purge",
            "restore",
            "approve",
            "move_in",
            "remove_",
            "fs::rename",
        ] {
            assert!(!code.contains(word), "scheduler mentions `{word}`");
        }
    }

    #[test]
    fn runs_only_when_due_and_only_reads() {
        let t = tempfile::tempdir().expect("tempdir");
        let base = fs::canonicalize(t.path()).expect("canon");
        let home = base.join("home");
        fs::create_dir_all(home.join(".claude/cache")).expect("mkdir");
        fs::write(home.join(".claude/cache/changelog.md"), b"x").expect("write");
        fs::create_dir_all(home.join("work")).expect("mkdir");
        fs::write(home.join("work/a.bin"), vec![0u8; 50]).expect("write");
        let (e, _) = Engine::open_with(
            &base.join("data"),
            Arc::new(FixedProcessProbe(ProcessCheck::NotRunning)),
        )
        .expect("open");
        let ctx = || {
            DetectContext::new(Environment::new(TargetOs::Linux).with_var("HOME", home.as_os_str()))
        };

        assert_eq!(
            e.run_scheduled_if_due(1_000, Some(ctx())).expect("off"),
            None,
            "off by default"
        );
        assert!(e.set_schedule(5, vec![]).is_err(), "only listed intervals");
        assert!(e.set_schedule(24, vec!["relative".into()]).is_err());
        let s = e
            .set_schedule(
                24,
                vec![
                    home.join("work").to_string_lossy().into_owned(),
                    home.join("missing").to_string_lossy().into_owned(),
                ],
            )
            .expect("set");
        assert_eq!(s.detection_interval_hours, 24);

        let now = 10 * HOUR_MS;
        let run = e
            .run_scheduled_if_due(now, Some(ctx()))
            .expect("run")
            .expect("due");
        assert_eq!((run.scans_completed, run.scans_failed), (1, 1));
        assert!(e.latest_discovery().expect("latest").is_some());
        assert_eq!(
            e.run_scheduled_if_due(now + HOUR_MS, Some(ctx()))
                .expect("not due"),
            None
        );
        assert!(e
            .run_scheduled_if_due(now + 25 * HOUR_MS, Some(ctx()))
            .expect("due")
            .is_some());

        // Nothing was moved or deleted by scheduled runs.
        assert!(home.join(".claude/cache/changelog.md").exists());
        assert!(e.list_quarantine().expect("q").is_empty());
        let next = e.schedule().expect("s").next_run_ms.expect("next");
        assert_eq!(next, now + 25 * HOUR_MS + 24 * HOUR_MS);
    }
}
