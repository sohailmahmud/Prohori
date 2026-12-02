//! Storage history for Insights, and Markdown reports (copied to the clipboard
//! by the UI; Prohori writes no report files).

use std::path::{Path, PathBuf};

use prohori_core::{Classification, ClassificationTotals, EvidenceKind};
use prohori_database::CleanupItemState;

use crate::api::discovery::ClassificationTotalsDto;
use crate::api::insights::*;
use crate::engine::{i, Engine};

fn totals_dto(t: &ClassificationTotals) -> ClassificationTotalsDto {
    ClassificationTotalsDto {
        protected: i(t.protected),
        unknown: i(t.unknown),
        review_required: i(t.review_required),
        verified_disposable: i(t.verified_disposable),
        total: i(t.total()),
    }
}

/// Binary (IEC) units, matching the UI.
pub fn fmt_bytes(b: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    if b < 1024 {
        return format!("{b} B");
    }
    let mut v = b as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    let digits = if v >= 100.0 {
        0
    } else if v >= 10.0 {
        1
    } else {
        2
    };
    format!("{v:.digits$} {}", UNITS[u])
}

/// `YYYY-MM-DD HH:MM UTC` from epoch milliseconds (proleptic Gregorian).
pub fn fmt_utc(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02} UTC",
        rem / 3600,
        (rem % 3600) / 60
    )
}

struct Paths {
    redact: bool,
    home: Option<PathBuf>,
}

impl Paths {
    fn show(&self, p: &Path) -> String {
        // Same form as the app (tildePath): `~` plus the platform's separator,
        // so Windows shows `~\.claude\cache` rather than a mixed `~/.claude\cache`.
        if let Some(rest) = self.home.as_ref().and_then(|h| p.strip_prefix(h).ok()) {
            if rest.as_os_str().is_empty() {
                return "~".into();
            }
            return format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display());
        }
        p.display().to_string()
    }

    /// A tool item: its name only when redacting; user-chosen paths never.
    fn item(&self, p: &Path, user_chosen: bool) -> String {
        match (self.redact, user_chosen) {
            (true, true) => "your review rule".into(),
            (true, false) => p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            (false, _) => self.show(p),
        }
    }
}

fn md_escape(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

impl Engine {
    pub fn storage_history(&self, limit: u32) -> anyhow::Result<StorageHistoryDto> {
        let db = self.db()?;
        let detections = db
            .discovery_history(limit.clamp(1, 500))?
            .into_iter()
            .map(|h| HistoryPointDto {
                run_id: h.run_id,
                started_at_ms: h.started_at_ms,
                totals: totals_dto(&h.totals),
                per_app: h
                    .per_app
                    .into_iter()
                    .map(|(name, b)| AppTotalDto { name, bytes: i(b) })
                    .collect(),
            })
            .collect();
        let folders = db
            .scan_root_history(limit.clamp(1, 500))?
            .into_iter()
            .map(|s| RootSeriesDto {
                root: s.root,
                points: s
                    .points
                    .into_iter()
                    .map(|p| RootPointDto {
                        session_id: p.session_id,
                        started_at_ms: p.started_at_ms,
                        logical_bytes: i(p.logical_bytes),
                        files: i(p.files),
                    })
                    .collect(),
            })
            .collect();
        Ok(StorageHistoryDto {
            detections,
            folders,
        })
    }

    /// Build a Markdown report from stored, measured data only.
    pub fn build_report(&self, redact: bool, home: Option<PathBuf>) -> anyhow::Result<String> {
        let home =
            home.or_else(|| prohori_discovery::DetectContext::current().and_then(|c| c.dirs.home));
        let paths = Paths { redact, home };
        let db = self.db()?;
        let mut out = String::new();
        let push = |out: &mut String, s: &str| {
            out.push_str(s);
            out.push('\n');
        };
        push(&mut out, "# Prohori storage report");
        push(&mut out, "");
        push(
            &mut out,
            &format!(
                "Generated {} · Prohori {} · {}",
                fmt_utc(prohori_core::now_utc_ms()),
                prohori_core::ENGINE_VERSION,
                if redact {
                    "paths removed"
                } else {
                    "home folder shown as ~"
                }
            ),
        );
        push(&mut out, "");
        push(
            &mut out,
            "Sizes are measured logical sizes. The report contains no file contents.",
        );

        match db.latest_completed_discovery()? {
            None => {
                push(&mut out, "");
                push(&mut out, "## Tool storage");
                push(&mut out, "");
                push(&mut out, "No completed detection yet.");
            }
            Some(run) => {
                let r = &run.report;
                push(&mut out, "");
                push(
                    &mut out,
                    &format!("## Tool storage (detected {})", fmt_utc(run.started_at_ms)),
                );
                push(&mut out, "");
                push(
                    &mut out,
                    "| Tool | Total | Protected | Unknown | Needs review | Verified disposable |",
                );
                push(&mut out, "|---|---:|---:|---:|---:|---:|");
                let mut all = ClassificationTotals::default();
                for a in &r.apps {
                    let mut t = ClassificationTotals::default();
                    for m in &a.resources {
                        t.add(m.resource.classification, m.logical_bytes);
                        all.add(m.resource.classification, m.logical_bytes);
                    }
                    push(
                        &mut out,
                        &format!(
                            "| {} | {} | {} | {} | {} | {} |",
                            md_escape(&a.display_name),
                            fmt_bytes(t.total()),
                            fmt_bytes(t.protected),
                            fmt_bytes(t.unknown),
                            fmt_bytes(t.review_required),
                            fmt_bytes(t.verified_disposable)
                        ),
                    );
                }
                push(
                    &mut out,
                    &format!(
                        "| **All** | **{}** | {} | {} | {} | {} |",
                        fmt_bytes(all.total()),
                        fmt_bytes(all.protected),
                        fmt_bytes(all.unknown),
                        fmt_bytes(all.review_required),
                        fmt_bytes(all.verified_disposable)
                    ),
                );

                let mut items: Vec<_> = r
                    .apps
                    .iter()
                    .flat_map(|a| {
                        a.resources
                            .iter()
                            .map(move |m| (a.display_name.as_str(), m))
                    })
                    .collect();
                items.sort_by_key(|x| std::cmp::Reverse(x.1.logical_bytes));
                push(&mut out, "");
                push(&mut out, "## Largest items");
                push(&mut out, "");
                push(&mut out, "| Item | Tool | Classification | Size |");
                push(&mut out, "|---|---|---|---:|");
                for (app, m) in items.iter().take(15) {
                    let user = m.resource.evidence.kind == EvidenceKind::UserRule;
                    push(
                        &mut out,
                        &format!(
                            "| {} | {} | {} | {} |",
                            md_escape(&paths.item(&m.resource.path, user)),
                            md_escape(app),
                            label(m.resource.classification),
                            fmt_bytes(m.logical_bytes)
                        ),
                    );
                }
            }
        }

        let history = db.discovery_history(500)?;
        if let (true, Some(first), Some(last)) =
            (history.len() >= 2, history.first(), history.last())
        {
            let (a, b) = (first.totals.total(), last.totals.total());
            let delta = if b >= a {
                format!("+{}", fmt_bytes(b - a))
            } else {
                format!("−{}", fmt_bytes(a - b))
            };
            push(&mut out, "");
            push(&mut out, "## Trend");
            push(&mut out, "");
            push(
                &mut out,
                &format!(
                    "Tool storage went from {} ({}) to {} ({}): {delta} over {} detections.",
                    fmt_bytes(a),
                    fmt_utc(first.started_at_ms),
                    fmt_bytes(b),
                    fmt_utc(last.started_at_ms),
                    history.len()
                ),
            );
        }

        let q = db.cleanup_items_in(&[CleanupItemState::Quarantined])?;
        push(&mut out, "");
        push(&mut out, "## Quarantine");
        push(&mut out, "");
        if q.is_empty() {
            push(&mut out, "Empty.");
        } else {
            let total: u64 = q.iter().map(|x| x.logical_bytes).sum();
            push(
                &mut out,
                &format!(
                    "{} items, {} (still using disk space until deleted).",
                    q.len(),
                    fmt_bytes(total)
                ),
            );
            for x in q.iter().take(15) {
                let user = x.detector_id == "prohori.user-rules";
                push(
                    &mut out,
                    &format!(
                        "- {} · {} · {}",
                        md_escape(&paths.item(Path::new(&x.original_path), user)),
                        md_escape(&x.app_name),
                        fmt_bytes(x.logical_bytes)
                    ),
                );
            }
        }

        let scans = db.list_scans(10)?;
        push(&mut out, "");
        push(&mut out, "## Recent folder scans");
        push(&mut out, "");
        if scans.is_empty() {
            push(&mut out, "None.");
        } else {
            for (n, s) in scans.iter().enumerate() {
                let folder = if redact {
                    format!("folder #{}", n + 1)
                } else {
                    paths.show(Path::new(&s.root_path))
                };
                push(
                    &mut out,
                    &format!(
                        "- {} · {} · {} · {} files · {}",
                        md_escape(&folder),
                        fmt_utc(s.started_at_ms),
                        fmt_bytes(s.totals.logical_bytes),
                        s.totals.files,
                        s.status.as_str()
                    ),
                );
            }
        }
        Ok(out)
    }
}

fn label(c: Classification) -> &'static str {
    match c {
        Classification::Protected => "Protected",
        Classification::Unknown => "Unknown",
        Classification::ReviewRequired => "Needs review",
        Classification::VerifiedDisposable => "Verified disposable",
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use prohori_platform::process::{FixedProcessProbe, ProcessCheck};

    use super::*;
    use crate::api::rules::UserRuleKindDto;
    use crate::api::scan::ScanRequest;

    #[test]
    fn formatting_helpers() {
        assert_eq!(fmt_bytes(0), "0 B");
        assert_eq!(fmt_bytes(1536), "1.50 KiB");
        assert_eq!(fmt_bytes(150 * 1024 * 1024), "150 MiB");
        assert_eq!(fmt_utc(0), "1970-01-01 00:00 UTC");
        assert_eq!(fmt_utc(1_764_400_000_000), "2025-11-29 07:06 UTC");
        assert_eq!(fmt_utc(951_782_400_000), "2000-02-29 00:00 UTC");
    }

    #[test]
    fn reports_are_measured_and_redaction_removes_every_path() {
        let t = tempfile::tempdir().expect("tempdir");
        let base = fs::canonicalize(t.path()).expect("canon");
        let home = base.join("home");
        for (rel, n) in [
            (".claude/cache/changelog.md", 300usize),
            (".claude/projects/secret-client/s.jsonl", 5000),
            ("client-acme-builds/out.bin", 4000),
        ] {
            let p = home.join(rel);
            fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
            fs::write(&p, vec![1u8; n]).expect("write");
        }
        let (e, _) = Engine::open_with(
            &base.join("data"),
            Arc::new(FixedProcessProbe(ProcessCheck::NotRunning)),
        )
        .expect("open");
        let ctx = || crate::test_support::host_ctx(&home);

        let empty = e.build_report(true, Some(home.clone())).expect("report");
        assert!(empty.contains("No completed detection yet."), "{empty}");

        e.add_user_rule(
            &home.join("client-acme-builds").to_string_lossy(),
            UserRuleKindDto::Review,
            "client",
            Some(ctx()),
        )
        .expect("rule");
        for _ in 0..2 {
            let p = e.prepare_discovery(Some(ctx())).expect("prepare");
            e.run_discovery(p, |_| true);
        }
        let s = e
            .prepare_scan(&ScanRequest {
                root_path: home
                    .join("client-acme-builds")
                    .to_string_lossy()
                    .into_owned(),
                concurrency: Some(1),
                stay_on_filesystem: true,
                top_files: 5,
                top_dirs: 5,
            })
            .expect("scan");
        e.run_prepared(s, |_| true);

        let full = e.build_report(false, Some(home.clone())).expect("full");
        assert!(full.contains("| Claude Code |"), "{full}");
        let sep = std::path::MAIN_SEPARATOR;
        assert!(
            full.contains(&format!("~{sep}.claude{sep}cache")),
            "home shown as ~"
        );
        assert!(full.contains("## Trend"));
        assert!(
            !full.contains(&home.to_string_lossy().to_string()),
            "absolute home path leaked"
        );

        let redacted = e.build_report(true, Some(home.clone())).expect("redacted");
        for leak in [
            "client-acme",
            "secret-client",
            "~/",
            home.to_string_lossy().as_ref(),
        ] {
            assert!(
                !redacted.contains(leak),
                "redacted report contains {leak:?}:\n{redacted}"
            );
        }
        assert!(redacted.contains("your review rule") && redacted.contains("folder #1"));

        let h = e.storage_history(50).expect("history");
        assert_eq!(h.detections.len(), 2);
        assert_eq!(h.folders.len(), 1);
    }
}
