//! Discovery orchestration: detect → classify (authoritative guards) → measure → persist.

use std::path::Path;
use std::time::Instant;

use prohori_classifier::Policy;
use prohori_core::{
    CancelToken, Classification, ClassificationTotals, Confidence, DiscoveredApp,
    DiscoveredLocation, DiscoveryReport, EntryKind, EvidenceKind, MeasuredResource, Resource,
    ResourceCategory, RiskLevel, ScanOptions, ScanStatus,
};
use prohori_discovery::{discover_classified, DetectContext, LocationStatus};
use prohori_filesystem::{entry_meta, validate_scan_root};

use crate::api::discovery::*;
use crate::engine::{entry_kind_dto, i, status_dto, Engine};

pub struct PreparedDiscovery {
    pub run_id: i64,
    ctx: DetectContext,
    cancel: CancelToken,
}

impl Engine {
    /// `ctx` is `None` in the app (real environment) and synthetic in tests.
    pub fn prepare_discovery(
        &self,
        ctx: Option<DetectContext>,
    ) -> anyhow::Result<PreparedDiscovery> {
        let ctx = self.detect_context(ctx)?;
        let run_id = self.db()?.begin_discovery(ctx.env.os.as_str())?;
        let cancel = CancelToken::new();
        self.active_discovery()?.insert(run_id, cancel.clone());
        Ok(PreparedDiscovery {
            run_id,
            ctx,
            cancel,
        })
    }

    pub fn cancel_discovery(&self, run_id: i64) -> bool {
        self.active_discovery()
            .ok()
            .and_then(|a| a.get(&run_id).map(CancelToken::cancel))
            .is_some()
    }

    pub fn run_discovery(
        &self,
        p: PreparedDiscovery,
        mut emit: impl FnMut(DiscoveryEvent) -> bool,
    ) {
        let started = Instant::now();
        let started_at_ms = prohori_core::now_utc_ms();
        let id = p.run_id;
        if !emit(dev(DiscoveryEventKind::Started, id)) {
            p.cancel.cancel();
        }
        let policy = Policy::default();
        // Detection + classifier guards + user-rule overlay: the authoritative classification.
        let detected = discover_classified(&p.ctx, &policy);
        let total: usize = detected.iter().map(|a| a.resources.len()).sum();
        let mut done = 0usize;
        let mut apps = Vec::new();
        for app in detected {
            let mut resources = Vec::new();
            for r in app.resources {
                if p.cancel.is_cancelled() {
                    break;
                }
                let mut e = dev(DiscoveryEventKind::Progress, id);
                e.done = u32::try_from(done).unwrap_or(u32::MAX);
                e.total = u32::try_from(total).unwrap_or(u32::MAX);
                e.current_path = Some(r.path.to_string_lossy().into_owned());
                if !emit(e) {
                    p.cancel.cancel();
                }
                resources.push(measure(r, &p.cancel));
                done += 1;
            }
            apps.push(DiscoveredApp {
                detector_id: app.detector_id.to_owned(),
                display_name: app.display_name.to_owned(),
                detector_version: app.detector_version.to_owned(),
                confidence: app.confidence,
                app_versions: app.app_versions,
                locations: app
                    .locations
                    .into_iter()
                    .map(|l| {
                        let (status, detail) = match l.status {
                            LocationStatus::Present => ("present", None),
                            LocationStatus::Missing => ("missing", None),
                            LocationStatus::NotInspected(d) => ("not_inspected", Some(d)),
                            LocationStatus::Inaccessible(d) => ("inaccessible", Some(d)),
                        };
                        DiscoveredLocation {
                            label: l.label,
                            path: l.path.to_string_lossy().into_owned(),
                            status: status.to_owned(),
                            detail,
                        }
                    })
                    .collect(),
                resources,
                notes: app.notes,
            });
            if p.cancel.is_cancelled() {
                break;
            }
        }
        if let Ok(mut a) = self.active_discovery() {
            a.remove(&id);
        }
        let report = DiscoveryReport {
            status: if p.cancel.is_cancelled() && done < total {
                ScanStatus::Cancelled
            } else {
                ScanStatus::Completed
            },
            os: p.ctx.env.os.as_str().to_owned(),
            apps,
            duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        };
        let warning = self
            .db()
            .and_then(|mut db| db.finish_discovery(id, &report).map_err(Into::into))
            .err()
            .map(|e| format!("results were not saved to history: {e}"));
        let mut e = dev(DiscoveryEventKind::Completed, id);
        e.done = u32::try_from(done).unwrap_or(u32::MAX);
        e.total = u32::try_from(total).unwrap_or(u32::MAX);
        e.report = Some(report_dto(id, started_at_ms, &report));
        e.persistence_warning = warning;
        emit(e);
    }

    pub fn latest_discovery(&self) -> anyhow::Result<Option<DiscoveryReportDto>> {
        Ok(self
            .db()?
            .latest_completed_discovery()?
            .map(|row| report_dto(row.id, row.started_at_ms, &row.report)))
    }
}

/// Measure a resource read-only. Links and special files are not followed.
fn measure(resource: Resource, cancel: &CancelToken) -> MeasuredResource {
    let unmeasured = |resource| MeasuredResource {
        resource,
        logical_bytes: 0,
        allocated_bytes: None,
        file_count: 0,
        measured_complete: false,
    };
    if cancel.is_cancelled() {
        return unmeasured(resource);
    }
    match resource.kind {
        EntryKind::Directory => {
            let Ok(root) = validate_scan_root(&resource.path) else {
                return unmeasured(resource);
            };
            let opts = ScanOptions {
                concurrency: 2,
                stay_on_filesystem: true,
                top_files: 0,
                top_dirs: 0,
                max_recorded_issues: 100,
            };
            match prohori_scanner::scan(&root, &opts, cancel, |_| {}) {
                Ok(rep) => {
                    let complete = rep.status == ScanStatus::Completed
                        && rep.totals.issues == rep.issues.len() as u64
                        && rep.issues.iter().all(|x| !x.kind.makes_incomplete())
                        && rep.root_children.iter().all(|c| c.complete);
                    MeasuredResource {
                        resource,
                        logical_bytes: rep.totals.logical_bytes,
                        allocated_bytes: rep.totals.allocated_bytes,
                        file_count: rep.totals.files,
                        measured_complete: complete,
                    }
                }
                Err(_) => unmeasured(resource),
            }
        }
        _ => match entry_meta(Path::new(&resource.path)) {
            Ok(m) => MeasuredResource {
                logical_bytes: m.logical_size,
                allocated_bytes: m.allocated_size,
                file_count: u64::from(m.kind == EntryKind::File),
                measured_complete: true,
                resource,
            },
            Err(_) => unmeasured(resource),
        },
    }
}

fn dev(kind: DiscoveryEventKind, run_id: i64) -> DiscoveryEvent {
    DiscoveryEvent {
        kind,
        run_id,
        done: 0,
        total: 0,
        current_path: None,
        report: None,
        error: None,
        persistence_warning: None,
    }
}

fn totals_dto(t: &ClassificationTotals) -> ClassificationTotalsDto {
    ClassificationTotalsDto {
        protected: i(t.protected),
        unknown: i(t.unknown),
        review_required: i(t.review_required),
        verified_disposable: i(t.verified_disposable),
        total: i(t.total()),
    }
}

fn class_dto(c: Classification) -> ClassificationDto {
    match c {
        Classification::Protected => ClassificationDto::Protected,
        Classification::Unknown => ClassificationDto::Unknown,
        Classification::ReviewRequired => ClassificationDto::ReviewRequired,
        Classification::VerifiedDisposable => ClassificationDto::VerifiedDisposable,
    }
}

fn conf_dto(c: Confidence) -> ConfidenceDto {
    match c {
        Confidence::Low => ConfidenceDto::Low,
        Confidence::Medium => ConfidenceDto::Medium,
        Confidence::High => ConfidenceDto::High,
    }
}

fn resource_dto(m: &MeasuredResource) -> ResourceDto {
    let r = &m.resource;
    ResourceDto {
        path: r.path.to_string_lossy().into_owned(),
        kind: entry_kind_dto(r.kind),
        category: match r.category {
            ResourceCategory::Credentials => ResourceCategoryDto::Credentials,
            ResourceCategory::Configuration => ResourceCategoryDto::Configuration,
            ResourceCategory::AiSessions => ResourceCategoryDto::AiSessions,
            ResourceCategory::UserContent => ResourceCategoryDto::UserContent,
            ResourceCategory::Extensions => ResourceCategoryDto::Extensions,
            ResourceCategory::AiModels => ResourceCategoryDto::AiModels,
            ResourceCategory::Installation => ResourceCategoryDto::Installation,
            ResourceCategory::Logs => ResourceCategoryDto::Logs,
            ResourceCategory::Cache => ResourceCategoryDto::Cache,
            ResourceCategory::ApplicationState => ResourceCategoryDto::ApplicationState,
            ResourceCategory::UserSelected => ResourceCategoryDto::UserSelected,
            ResourceCategory::Unrecognized => ResourceCategoryDto::Unrecognized,
        },
        classification: class_dto(r.classification),
        risk: match r.risk {
            RiskLevel::Low => RiskLevelDto::Low,
            RiskLevel::Medium => RiskLevelDto::Medium,
            RiskLevel::High => RiskLevelDto::High,
            RiskLevel::Critical => RiskLevelDto::Critical,
        },
        confidence: conf_dto(r.confidence),
        evidence_kind: match r.evidence.kind {
            EvidenceKind::OfficialDocumentation => EvidenceKindDto::OfficialDocumentation,
            EvidenceKind::CommunityReport => EvidenceKindDto::CommunityReport,
            EvidenceKind::ProhoriPolicy => EvidenceKindDto::ProhoriPolicy,
            EvidenceKind::UserRule => EvidenceKindDto::UserRule,
        },
        evidence_summary: r.evidence.summary.clone(),
        source_url: r.evidence.source_url.clone(),
        policy_notes: r.policy_notes.clone(),
        logical_bytes: i(m.logical_bytes),
        allocated_bytes: m.allocated_bytes.map(i),
        file_count: i(m.file_count),
        measured_complete: m.measured_complete,
        cleanup_eligible: r.cleanup_eligible(),
    }
}

fn report_dto(run_id: i64, started_at_ms: i64, r: &DiscoveryReport) -> DiscoveryReportDto {
    DiscoveryReportDto {
        run_id,
        status: status_dto(r.status),
        os: r.os.clone(),
        started_at_ms,
        duration_ms: i(r.duration_ms),
        apps: r
            .apps
            .iter()
            .map(|a| {
                let mut t = ClassificationTotals::default();
                for m in &a.resources {
                    t.add(m.resource.classification, m.logical_bytes);
                }
                DiscoveredAppDto {
                    detector_id: a.detector_id.clone(),
                    display_name: a.display_name.clone(),
                    detector_version: a.detector_version.clone(),
                    confidence: conf_dto(a.confidence),
                    app_versions: a.app_versions.clone(),
                    locations: a
                        .locations
                        .iter()
                        .map(|l| LocationDto {
                            label: l.label.clone(),
                            path: l.path.clone(),
                            status: match l.status.as_str() {
                                "present" => LocationStatusDto::Present,
                                "missing" => LocationStatusDto::Missing,
                                "not_inspected" => LocationStatusDto::NotInspected,
                                _ => LocationStatusDto::Inaccessible,
                            },
                            detail: l.detail.clone(),
                        })
                        .collect(),
                    resources: a.resources.iter().map(resource_dto).collect(),
                    notes: a.notes.clone(),
                    totals: totals_dto(&t),
                }
            })
            .collect(),
        totals: totals_dto(&ClassificationTotals::of_apps(&r.apps)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::scan::ScanStatusDto;
    use prohori_platform::{Environment, TargetOs};

    fn fake_home() -> tempfile::TempDir {
        let t = tempfile::tempdir().expect("tempdir");
        let c = t.path().join(".claude");
        std::fs::create_dir_all(c.join("projects/p")).expect("mkdir");
        std::fs::write(c.join("projects/p/s.jsonl"), vec![0u8; 1000]).expect("write");
        std::fs::create_dir_all(c.join("cache")).expect("mkdir");
        std::fs::write(c.join("cache/changelog.md"), vec![0u8; 200]).expect("write");
        std::fs::write(c.join("settings.json"), vec![0u8; 30]).expect("write");
        std::fs::create_dir_all(c.join("weird")).expect("mkdir");
        std::fs::write(c.join("weird/blob"), vec![0u8; 7]).expect("write");
        // A detector would call this cache disposable, but it hides a secret.
        let codex = t.path().join(".codex");
        std::fs::create_dir_all(&codex).expect("mkdir");
        std::fs::write(codex.join("auth.json"), vec![0u8; 50]).expect("write");
        t
    }

    fn ctx(home: &Path) -> DetectContext {
        DetectContext::new(Environment::new(TargetOs::Linux).with_var("HOME", home.as_os_str()))
    }

    #[test]
    fn discovery_classifies_measures_and_persists() {
        let data = tempfile::tempdir().expect("tempdir");
        let home = fake_home();
        let (engine, _) = Engine::open(data.path()).expect("open");
        assert!(engine.latest_discovery().expect("latest").is_none());
        let p = engine
            .prepare_discovery(Some(ctx(home.path())))
            .expect("prepare");
        let mut events = Vec::new();
        engine.run_discovery(p, |e| {
            events.push(e);
            true
        });
        let last = events.last().expect("events");
        assert_eq!(last.kind, DiscoveryEventKind::Completed);
        assert!(last.persistence_warning.is_none());
        let rep = last.report.clone().expect("report");
        assert_eq!(rep.status, ScanStatusDto::Completed);
        assert_eq!(rep.totals.protected, 1000 + 30 + 50);
        assert_eq!(rep.totals.verified_disposable, 200);
        assert_eq!(rep.totals.unknown, 7);
        assert_eq!(rep.totals.total, 1287);
        for a in &rep.apps {
            for r in &a.resources {
                assert_eq!(
                    r.cleanup_eligible,
                    r.classification == ClassificationDto::VerifiedDisposable
                );
            }
        }
        let stored = engine.latest_discovery().expect("latest").expect("some");
        assert_eq!(stored.totals, rep.totals);
        assert_eq!(stored.apps, rep.apps);
    }

    #[test]
    fn classifier_overrides_detector_inside_disposable_cache() {
        let data = tempfile::tempdir().expect("tempdir");
        let home = fake_home();
        std::fs::write(home.path().join(".claude/cache/id_ed25519"), b"k").expect("write");
        let (engine, _) = Engine::open(data.path()).expect("open");
        let p = engine
            .prepare_discovery(Some(ctx(home.path())))
            .expect("prepare");
        let mut report = None;
        engine.run_discovery(p, |e| {
            if let Some(r) = e.report {
                report = Some(r);
            }
            true
        });
        let rep = report.expect("report");
        let cache = rep.apps[0]
            .resources
            .iter()
            .find(|r| r.path.ends_with("/cache"))
            .expect("cache");
        assert_eq!(cache.classification, ClassificationDto::ReviewRequired);
        assert!(!cache.cleanup_eligible);
        assert!(cache.policy_notes.iter().any(|n| n.contains("id_ed25519")));
        assert_eq!(rep.totals.verified_disposable, 0);
    }

    #[test]
    fn cancelled_discovery_is_not_current() {
        let data = tempfile::tempdir().expect("tempdir");
        let home = fake_home();
        let (engine, _) = Engine::open(data.path()).expect("open");
        let p = engine
            .prepare_discovery(Some(ctx(home.path())))
            .expect("prepare");
        engine.run_discovery(p, |_| false); // receiver gone ⇒ cancel
        assert!(engine.latest_discovery().expect("latest").is_none());
    }

    #[test]
    fn interrupted_discovery_is_reconciled_on_open() {
        let data = tempfile::tempdir().expect("tempdir");
        let home = fake_home();
        {
            let (engine, _) = Engine::open(data.path()).expect("open");
            let _p = engine
                .prepare_discovery(Some(ctx(home.path())))
                .expect("prepare");
        }
        let (_, info) = Engine::open(data.path()).expect("reopen");
        assert_eq!(info.interrupted_discoveries_recovered, 1);
    }
}
