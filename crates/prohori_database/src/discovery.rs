use std::path::PathBuf;

use prohori_core::{
    Classification, Confidence, DiscoveredApp, DiscoveredLocation, DiscoveryReport, ENGINE_VERSION,
    EntryKind, Evidence, EvidenceKind, MeasuredResource, ProhoriError, Resource, ResourceCategory,
    Result, RiskLevel, ScanStatus, now_utc_ms,
};
use rusqlite::{OptionalExtension, params};

use crate::{Database, db_err};

/// A stored discovery run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveryRunRow {
    pub id: i64,
    pub started_at_ms: i64,
    pub finished_at_ms: Option<i64>,
    pub error_message: Option<String>,
    pub report: DiscoveryReport,
}

fn i(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}
fn u(v: i64) -> u64 {
    u64::try_from(v).unwrap_or(0)
}
fn lines(v: &[String]) -> String {
    v.join("\n")
}
fn unlines(s: String) -> Vec<String> {
    if s.is_empty() {
        Vec::new()
    } else {
        s.split('\n').map(str::to_owned).collect()
    }
}
fn bad(what: &str, v: &str) -> ProhoriError {
    ProhoriError::Database(format!("unexpected {what} value in database: {v}"))
}

impl Database {
    pub fn begin_discovery(&self, os: &str) -> Result<i64> {
        self.conn()
            .execute(
                "INSERT INTO discovery_runs (status, os, started_at_ms, engine_version) VALUES ('running', ?1, ?2, ?3)",
                params![os, now_utc_ms(), ENGINE_VERSION],
            )
            .map_err(db_err)?;
        Ok(self.conn().last_insert_rowid())
    }

    pub fn finish_discovery(&mut self, id: i64, report: &DiscoveryReport) -> Result<()> {
        let tx = self.conn_mut().transaction().map_err(db_err)?;
        let n = tx
            .execute(
                "UPDATE discovery_runs SET status = ?2, finished_at_ms = ?3, duration_ms = ?4
                 WHERE id = ?1 AND status = 'running'",
                params![
                    id,
                    report.status.as_str(),
                    now_utc_ms(),
                    i(report.duration_ms)
                ],
            )
            .map_err(db_err)?;
        if n != 1 {
            return Err(ProhoriError::NotFound(format!(
                "running discovery run {id}"
            )));
        }
        for (pos, app) in report.apps.iter().enumerate() {
            tx.execute(
                "INSERT INTO discovered_apps (run_id, position, detector_id, display_name, detector_version, confidence, app_versions, notes)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![id, pos as i64, app.detector_id, app.display_name, app.detector_version,
                    app.confidence.as_str(), lines(&app.app_versions), lines(&app.notes)],
            )
            .map_err(db_err)?;
            let app_id = tx.last_insert_rowid();
            for (p, l) in app.locations.iter().enumerate() {
                tx.execute(
                    "INSERT INTO discovered_locations (app_id, position, label, path, status, detail) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![app_id, p as i64, l.label, l.path, l.status, l.detail],
                )
                .map_err(db_err)?;
            }
            for (p, m) in app.resources.iter().enumerate() {
                let r = &m.resource;
                tx.execute(
                    "INSERT INTO discovered_resources (app_id, position, path, kind, category, classification, risk, confidence,
                        evidence_kind, evidence_summary, source_url, policy_notes, logical_bytes, allocated_bytes, file_count, measured_complete)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                    params![app_id, p as i64, r.path.to_string_lossy(), r.kind.as_str(), r.category.as_str(),
                        r.classification.as_str(), r.risk.as_str(), r.confidence.as_str(), r.evidence.kind.as_str(),
                        r.evidence.summary, r.evidence.source_url, lines(&r.policy_notes), i(m.logical_bytes),
                        m.allocated_bytes.map(i), i(m.file_count), m.measured_complete],
                )
                .map_err(db_err)?;
            }
        }
        tx.commit().map_err(db_err)
    }

    pub fn fail_discovery(&self, id: i64, message: &str) -> Result<()> {
        self.conn()
            .execute(
                "UPDATE discovery_runs SET status = 'failed', finished_at_ms = ?2, error_message = ?3 WHERE id = ?1 AND status = 'running'",
                params![id, now_utc_ms(), message],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn mark_interrupted_discoveries(&self) -> Result<usize> {
        self.conn()
            .execute(
                "UPDATE discovery_runs SET status = 'interrupted', finished_at_ms = ?1 WHERE status = 'running'",
                params![now_utc_ms()],
            )
            .map_err(db_err)
    }

    /// Most recent *completed* discovery run, the only kind shown as current.
    pub fn latest_completed_discovery(&self) -> Result<Option<DiscoveryRunRow>> {
        let id: Option<i64> = self
            .conn()
            .query_row(
                "SELECT id FROM discovery_runs WHERE status = 'completed' ORDER BY started_at_ms DESC, id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        id.map(|id| self.load_discovery(id)).transpose()
    }

    pub fn load_discovery(&self, id: i64) -> Result<DiscoveryRunRow> {
        let (status, os, started, finished, duration, error): (String, String, i64, Option<i64>, Option<i64>, Option<String>) = self
            .conn()
            .query_row(
                "SELECT status, os, started_at_ms, finished_at_ms, duration_ms, error_message FROM discovery_runs WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| ProhoriError::NotFound(format!("discovery run {id}")))?;
        let mut apps = Vec::new();
        let mut stmt = self
            .conn()
            .prepare("SELECT id, detector_id, display_name, detector_version, confidence, app_versions, notes FROM discovered_apps WHERE run_id = ?1 ORDER BY position")
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![id], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                ))
            })
            .map_err(db_err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_err)?;
        for (app_id, detector_id, display_name, detector_version, conf, versions, notes) in rows {
            apps.push(DiscoveredApp {
                detector_id,
                display_name,
                detector_version,
                confidence: Confidence::parse(&conf).ok_or_else(|| bad("confidence", &conf))?,
                app_versions: unlines(versions),
                locations: self.load_locations(app_id)?,
                resources: self.load_resources(app_id)?,
                notes: unlines(notes),
            });
        }
        Ok(DiscoveryRunRow {
            id,
            started_at_ms: started,
            finished_at_ms: finished,
            error_message: error,
            report: DiscoveryReport {
                status: ScanStatus::parse(&status).ok_or_else(|| bad("status", &status))?,
                os,
                apps,
                duration_ms: duration.map_or(0, u),
            },
        })
    }

    fn load_locations(&self, app_id: i64) -> Result<Vec<DiscoveredLocation>> {
        let mut stmt = self
            .conn()
            .prepare("SELECT label, path, status, detail FROM discovered_locations WHERE app_id = ?1 ORDER BY position")
            .map_err(db_err)?;
        stmt.query_map(params![app_id], |r| {
            Ok(DiscoveredLocation {
                label: r.get(0)?,
                path: r.get(1)?,
                status: r.get(2)?,
                detail: r.get(3)?,
            })
        })
        .map_err(db_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db_err)
    }

    fn load_resources(&self, app_id: i64) -> Result<Vec<MeasuredResource>> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT path, kind, category, classification, risk, confidence, evidence_kind, evidence_summary, source_url,
                        policy_notes, logical_bytes, allocated_bytes, file_count, measured_complete
                 FROM discovered_resources WHERE app_id = ?1 ORDER BY position",
            )
            .map_err(db_err)?;
        type Row = (
            String,
            String,
            String,
            String,
            String,
            String,
            String,
            String,
            Option<String>,
            String,
            i64,
            Option<i64>,
            i64,
            bool,
        );
        let rows: Vec<Row> = stmt
            .query_map(params![app_id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                    r.get(12)?,
                    r.get(13)?,
                ))
            })
            .map_err(db_err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_err)?;
        rows.into_iter()
            .map(
                |(
                    path,
                    kind,
                    cat,
                    class,
                    risk,
                    conf,
                    ek,
                    summary,
                    url,
                    notes,
                    lb,
                    ab,
                    fc,
                    complete,
                )| {
                    Ok(MeasuredResource {
                        resource: Resource {
                            path: PathBuf::from(path),
                            kind: EntryKind::parse(&kind).ok_or_else(|| bad("kind", &kind))?,
                            category: ResourceCategory::parse(&cat)
                                .ok_or_else(|| bad("category", &cat))?,
                            // An unrecognised stored classification must never become anything but protected.
                            classification: Classification::parse(&class)
                                .unwrap_or(Classification::Protected),
                            risk: RiskLevel::parse(&risk).ok_or_else(|| bad("risk", &risk))?,
                            confidence: Confidence::parse(&conf)
                                .ok_or_else(|| bad("confidence", &conf))?,
                            evidence: Evidence {
                                kind: EvidenceKind::parse(&ek)
                                    .ok_or_else(|| bad("evidence kind", &ek))?,
                                summary,
                                source_url: url,
                            },
                            policy_notes: unlines(notes),
                        },
                        logical_bytes: u(lb),
                        allocated_bytes: ab.map(u),
                        file_count: u(fc),
                        measured_complete: complete,
                    })
                },
            )
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DiscoveryReport {
        DiscoveryReport {
            status: ScanStatus::Completed,
            os: "linux".into(),
            duration_ms: 42,
            apps: vec![DiscoveredApp {
                detector_id: "anthropic.claude-code".into(),
                display_name: "Claude Code".into(),
                detector_version: "1.0.0".into(),
                confidence: Confidence::High,
                app_versions: vec!["2.1.300".into(), "2.1.301".into()],
                locations: vec![DiscoveredLocation {
                    label: "Config".into(),
                    path: "/h/.claude".into(),
                    status: "present".into(),
                    detail: None,
                }],
                resources: vec![MeasuredResource {
                    resource: Resource {
                        path: "/h/.claude/projects".into(),
                        kind: EntryKind::Directory,
                        category: ResourceCategory::AiSessions,
                        classification: Classification::Protected,
                        risk: RiskLevel::Critical,
                        confidence: Confidence::High,
                        evidence: Evidence {
                            kind: EvidenceKind::OfficialDocumentation,
                            summary: "Transcripts".into(),
                            source_url: Some(
                                "https://code.claude.com/docs/en/claude-directory".into(),
                            ),
                        },
                        policy_notes: vec!["note a".into(), "note b".into()],
                    },
                    logical_bytes: 1234,
                    allocated_bytes: Some(4096),
                    file_count: 3,
                    measured_complete: true,
                }],
                notes: vec![],
            }],
        }
    }

    #[test]
    fn round_trip_and_latest() {
        let mut db = Database::open_in_memory().expect("db");
        assert!(db.latest_completed_discovery().expect("latest").is_none());
        let id = db.begin_discovery("linux").expect("begin");
        db.finish_discovery(id, &sample()).expect("finish");
        let row = db
            .latest_completed_discovery()
            .expect("latest")
            .expect("some");
        assert_eq!(row.id, id);
        assert_eq!(row.report, sample());
        assert!(
            db.finish_discovery(id, &sample()).is_err(),
            "cannot finish twice"
        );
    }

    #[test]
    fn failed_cancelled_and_interrupted_runs_are_not_current() {
        let mut db = Database::open_in_memory().expect("db");
        let ok = db.begin_discovery("linux").expect("begin");
        db.finish_discovery(ok, &sample()).expect("finish");
        let cancelled = db.begin_discovery("linux").expect("begin");
        let mut c = sample();
        c.status = ScanStatus::Cancelled;
        db.finish_discovery(cancelled, &c).expect("finish");
        let failed = db.begin_discovery("linux").expect("begin");
        db.fail_discovery(failed, "boom").expect("fail");
        db.begin_discovery("linux").expect("begin");
        assert_eq!(db.mark_interrupted_discoveries().expect("mark"), 1);
        assert_eq!(
            db.latest_completed_discovery()
                .expect("latest")
                .expect("some")
                .id,
            ok
        );
        assert_eq!(
            db.load_discovery(failed)
                .expect("load")
                .error_message
                .as_deref(),
            Some("boom")
        );
    }

    #[test]
    fn database_rejects_invalid_classification() {
        let mut db = Database::open_in_memory().expect("db");
        let id = db.begin_discovery("linux").expect("begin");
        db.finish_discovery(id, &sample()).expect("finish");
        let err = db.conn().execute(
            "UPDATE discovered_resources SET classification = 'safe'",
            [],
        );
        assert!(
            err.is_err(),
            "CHECK constraint must reject unknown classifications"
        );
    }
}
