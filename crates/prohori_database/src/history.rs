//! Read-only history queries for Insights. Only completed runs are used, so a
//! cancelled or failed run never shows up as a dip in a trend.

use std::collections::BTreeMap;

use prohori_core::{Classification, ClassificationTotals, Result};
use rusqlite::params;

use crate::{Database, db_err};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryPoint {
    pub run_id: i64,
    pub started_at_ms: i64,
    pub totals: ClassificationTotals,
    /// (tool display name, total bytes), sorted by name.
    pub per_app: Vec<(String, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootPoint {
    pub session_id: i64,
    pub started_at_ms: i64,
    pub logical_bytes: u64,
    pub files: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootSeries {
    pub root: String,
    pub points: Vec<RootPoint>,
}

fn u(v: i64) -> u64 {
    u64::try_from(v).unwrap_or(0)
}

impl Database {
    /// The latest `limit` completed detection runs, oldest first.
    pub fn discovery_history(&self, limit: u32) -> Result<Vec<HistoryPoint>> {
        let mut runs: BTreeMap<(i64, i64), HistoryPoint> = BTreeMap::new();
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT id, started_at_ms FROM discovery_runs WHERE status = 'completed'
                 ORDER BY started_at_ms DESC, id DESC LIMIT ?1",
            )
            .map_err(db_err)?;
        let ids = stmt
            .query_map(params![limit], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
            })
            .map_err(db_err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_err)?;
        for (id, started) in &ids {
            runs.insert(
                (*started, *id),
                HistoryPoint {
                    run_id: *id,
                    started_at_ms: *started,
                    totals: ClassificationTotals::default(),
                    per_app: Vec::new(),
                },
            );
        }
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT a.display_name, res.classification, SUM(res.logical_bytes)
                 FROM discovered_apps a JOIN discovered_resources res ON res.app_id = a.id
                 WHERE a.run_id = ?1 GROUP BY a.display_name, res.classification",
            )
            .map_err(db_err)?;
        for point in runs.values_mut() {
            let rows = stmt
                .query_map(params![point.run_id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(db_err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(db_err)?;
            let mut apps: BTreeMap<String, u64> = BTreeMap::new();
            for (app, class, bytes) in rows {
                let bytes = u(bytes);
                // CHECK constraints guarantee a valid class; count unknowns as protected.
                point.totals.add(
                    Classification::parse(&class).unwrap_or(Classification::Protected),
                    bytes,
                );
                *apps.entry(app).or_default() += bytes;
            }
            point.per_app = apps.into_iter().collect();
        }
        Ok(runs.into_values().collect())
    }

    /// Completed folder scans grouped by root, oldest first within each root.
    pub fn scan_root_history(&self, per_root_limit: u32) -> Result<Vec<RootSeries>> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT id, root_path, started_at_ms, logical_bytes, files FROM scan_sessions
                 WHERE status = 'completed' ORDER BY root_path, started_at_ms, id",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            })
            .map_err(db_err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_err)?;
        let mut by_root: BTreeMap<String, Vec<RootPoint>> = BTreeMap::new();
        for (id, root, started, bytes, files) in rows {
            by_root.entry(root).or_default().push(RootPoint {
                session_id: id,
                started_at_ms: started,
                logical_bytes: u(bytes),
                files: u(files),
            });
        }
        Ok(by_root
            .into_iter()
            .map(|(root, mut points)| {
                let keep = per_root_limit as usize;
                if points.len() > keep {
                    points.drain(..points.len() - keep);
                }
                RootSeries { root, points }
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prohori_core::{
        Confidence, DiscoveredApp, DiscoveryReport, EntryKind, Evidence, EvidenceKind,
        MeasuredResource, Resource, ResourceCategory, RiskLevel, ScanReport, ScanStatus,
        ScanTotals,
    };

    fn app(name: &str, items: &[(Classification, u64)]) -> DiscoveredApp {
        DiscoveredApp {
            detector_id: name.to_lowercase(),
            display_name: name.into(),
            detector_version: "1".into(),
            confidence: Confidence::High,
            app_versions: vec![],
            locations: vec![],
            notes: vec![],
            resources: items
                .iter()
                .enumerate()
                .map(|(i, (c, b))| MeasuredResource {
                    resource: Resource {
                        path: format!("/h/{name}/{i}").into(),
                        kind: EntryKind::Directory,
                        category: ResourceCategory::Cache,
                        classification: *c,
                        risk: RiskLevel::Low,
                        confidence: Confidence::High,
                        evidence: Evidence {
                            kind: EvidenceKind::OfficialDocumentation,
                            summary: String::new(),
                            source_url: None,
                        },
                        policy_notes: vec![],
                    },
                    logical_bytes: *b,
                    allocated_bytes: None,
                    file_count: 1,
                    measured_complete: true,
                })
                .collect(),
        }
    }

    fn run(db: &mut Database, status: ScanStatus, apps: Vec<DiscoveredApp>) {
        let id = db.begin_discovery("linux").expect("begin");
        db.finish_discovery(
            id,
            &DiscoveryReport {
                status,
                os: "linux".into(),
                apps,
                duration_ms: 1,
            },
        )
        .expect("finish");
    }

    #[test]
    fn history_uses_completed_runs_in_order_with_per_app_totals() {
        let mut db = Database::open_in_memory().expect("db");
        run(
            &mut db,
            ScanStatus::Completed,
            vec![app("npm", &[(Classification::VerifiedDisposable, 100)])],
        );
        run(
            &mut db,
            ScanStatus::Cancelled,
            vec![app("npm", &[(Classification::VerifiedDisposable, 1)])],
        );
        run(
            &mut db,
            ScanStatus::Completed,
            vec![
                app(
                    "npm",
                    &[
                        (Classification::VerifiedDisposable, 250),
                        (Classification::Unknown, 5),
                    ],
                ),
                app("Gradle", &[(Classification::ReviewRequired, 1000)]),
            ],
        );
        let h = db.discovery_history(10).expect("history");
        assert_eq!(h.len(), 2, "cancelled run excluded");
        assert!(h[0].started_at_ms <= h[1].started_at_ms);
        assert_eq!(h[0].totals.verified_disposable, 100);
        assert_eq!(h[1].totals.total(), 1255);
        assert_eq!(
            h[1].per_app,
            vec![("Gradle".to_owned(), 1000), ("npm".to_owned(), 255)]
        );
        assert_eq!(
            db.discovery_history(1).expect("h").len(),
            1,
            "limit keeps the latest"
        );
    }

    #[test]
    fn scan_roots_are_grouped_and_limited() {
        let mut db = Database::open_in_memory().expect("db");
        for (root, bytes) in [("/a", 10u64), ("/a", 20), ("/b", 5), ("/a", 30)] {
            let id = db.begin_scan(root).expect("begin");
            db.finish_scan(
                id,
                &ScanReport {
                    root: root.into(),
                    status: ScanStatus::Completed,
                    totals: ScanTotals {
                        logical_bytes: bytes,
                        files: 1,
                        ..ScanTotals::default()
                    },
                    root_children: vec![],
                    top_files: vec![],
                    top_dirs: vec![],
                    issues: vec![],
                    duration_ms: 1,
                },
            )
            .expect("finish");
        }
        let failed = db.begin_scan("/a").expect("begin");
        db.fail_scan(failed, "x").expect("fail");
        let series = db.scan_root_history(2).expect("series");
        assert_eq!(series.len(), 2);
        let a = &series[0];
        assert_eq!(a.root, "/a");
        assert_eq!(
            a.points.iter().map(|p| p.logical_bytes).collect::<Vec<_>>(),
            [20, 30]
        );
    }
}
