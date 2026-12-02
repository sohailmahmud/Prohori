//! Cleanup planning: preview, approval and revalidation.
//!
//! This crate never changes the filesystem (a test enforces it). It decides
//! *what may be offered* and *whether an approved item is still exactly what was
//! previewed*; `prohori_quarantine` performs the move.
//!
//! Rules (docs/security/CLEANUP_SAFETY.md):
//! - Offered: `VerifiedDisposable`, and `ReviewRequired` with low risk. Never
//!   `Protected` or `Unknown`; never high-risk review items.
//! - A candidate is blocked if its tool is running (or that cannot be checked),
//!   identity cannot be verified, it is on another volume than the quarantine,
//!   it cannot be moved with the user's permissions, or it was not fully measured.
//! - An approval is valid once, for one preview, within [`PREVIEW_TTL`], only for
//!   unblocked candidates, with a per-item acknowledgement for review items and an
//!   explicit "quarantine is not a backup" acknowledgement.
//! - Immediately before moving, each item is revalidated: tool not running, same
//!   classification from a fresh detection, same identity, mtime, size and file count.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use prohori_classifier::Policy;
use prohori_core::{CancelToken, Classification, EntryKind, Resource, ScanOptions, ScanStatus};
use prohori_discovery::{DetectContext, Detector, builtin_detectors, discover_classified};
use prohori_filesystem::validate_scan_root;
use prohori_platform::process::{ProcessCheck, ProcessProbe};
use prohori_quarantine::{Identity, QuarantineError, check_movable, identity};

/// How long a preview may be approved after it was produced.
pub const PREVIEW_TTL: Duration = Duration::from_secs(15 * 60);

/// What was observed at preview time; the move only proceeds if it still holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fingerprint {
    pub identity: Identity,
    pub parent: Identity,
    pub logical_bytes: u64,
    pub file_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blocker {
    ToolRunning(Vec<String>),
    ProcessCheckUnavailable(String),
    IdentityUnsupported,
    DifferentVolume,
    NotMovable(String),
    IncompleteMeasurement,
    NotPlainEntry,
    Inaccessible(String),
}

impl Blocker {
    pub fn message(&self, app: &str) -> String {
        match self {
            Blocker::ToolRunning(p) => format!("{app} is running ({}). Close it and review again.", p.join(", ")),
            Blocker::ProcessCheckUnavailable(r) => format!("Prohori cannot confirm {app} is closed: {r}."),
            Blocker::IdentityUnsupported => "File identity cannot be verified on this platform yet.".into(),
            Blocker::DifferentVolume => "It is on a different drive than Prohori's quarantine, so it cannot be moved there. Prohori does not delete permanently in this version.".into(),
            Blocker::NotMovable(r) => format!("Cannot be moved with your permissions: {r}."),
            Blocker::IncompleteMeasurement => "Parts of it could not be read, so it cannot be verified.".into(),
            Blocker::NotPlainEntry => "Only plain files and folders can be cleaned.".into(),
            Blocker::Inaccessible(r) => format!("Could not be inspected: {r}."),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Candidate {
    pub id: u32,
    pub detector_id: String,
    pub detector_version: String,
    pub app_name: String,
    /// Post-classifier resource.
    pub resource: Resource,
    pub fingerprint: Option<Fingerprint>,
    pub blockers: Vec<Blocker>,
    /// Review-required items need a per-item acknowledgement.
    pub requires_acknowledgement: bool,
    pub selected_by_default: bool,
    pub consequences: Vec<String>,
}

impl Candidate {
    pub fn is_blocked(&self) -> bool {
        !self.blockers.is_empty() || self.fingerprint.is_none()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotOffered {
    pub protected: u32,
    pub unknown: u32,
    pub high_risk_review: u32,
}

#[derive(Clone, Debug)]
pub struct Preview {
    pub id: u64,
    pub created: Instant,
    pub created_at_ms: i64,
    pub candidates: Vec<Candidate>,
    pub not_offered: NotOffered,
}

/// May this classified resource be offered for cleanup at all?
/// Single definition lives in the classifier.
pub use prohori_classifier::offerable;

pub struct Planner<'a> {
    pub ctx: &'a DetectContext,
    pub probe: &'a dyn ProcessProbe,
    /// Device of the quarantine store; `None` if the store is unavailable.
    pub store_device: Option<u64>,
    pub policy: Policy,
}

impl Planner<'_> {
    fn detectors(&self) -> Vec<Box<dyn Detector>> {
        builtin_detectors()
            .into_iter()
            .filter(|d| d.manifest().platforms.contains(&self.ctx.env.os))
            .collect()
    }

    pub fn preview(&self, id: u64) -> Preview {
        let mut candidates = Vec::new();
        let mut not_offered = NotOffered::default();
        let detectors = self.detectors();
        // One authoritative classification for the whole run (guards + user rules).
        for app in discover_classified(self.ctx, &self.policy) {
            let Some(det) = detectors
                .iter()
                .find(|d| d.manifest().id == app.detector_id)
            else {
                continue;
            };
            let m = det.manifest();
            let running = self.probe.check(m.process_names);
            for r in app.resources {
                if !offerable(&r) {
                    match r.classification {
                        Classification::Protected => not_offered.protected += 1,
                        Classification::Unknown => not_offered.unknown += 1,
                        _ => not_offered.high_risk_review += 1,
                    }
                    continue;
                }
                let mut blockers = Vec::new();
                match &running {
                    ProcessCheck::NotRunning => {}
                    ProcessCheck::Running(p) => blockers.push(Blocker::ToolRunning(p.clone())),
                    ProcessCheck::Unavailable(why) => {
                        blockers.push(Blocker::ProcessCheckUnavailable(why.clone()))
                    }
                }
                let fingerprint = match fingerprint(&r.path) {
                    Ok(f) => {
                        if !matches!(f.identity.kind, EntryKind::File | EntryKind::Directory) {
                            blockers.push(Blocker::NotPlainEntry);
                        }
                        if self.store_device != Some(f.identity.device) {
                            blockers.push(Blocker::DifferentVolume);
                        }
                        if let Err(why) =
                            check_movable(&r.path, f.identity.kind == EntryKind::Directory)
                        {
                            blockers.push(Blocker::NotMovable(why));
                        }
                        Some(f)
                    }
                    Err(FingerprintError::Unsupported) => {
                        blockers.push(Blocker::IdentityUnsupported);
                        None
                    }
                    Err(FingerprintError::Incomplete) => {
                        blockers.push(Blocker::IncompleteMeasurement);
                        None
                    }
                    Err(FingerprintError::Other(why)) => {
                        blockers.push(Blocker::Inaccessible(why));
                        None
                    }
                };
                let review = r.classification == Classification::ReviewRequired;
                let consequences = consequences(&r, app.display_name);
                let blocked = !blockers.is_empty() || fingerprint.is_none();
                candidates.push(Candidate {
                    id: u32::try_from(candidates.len() + 1).unwrap_or(u32::MAX),
                    detector_id: m.id.to_owned(),
                    detector_version: m.version.to_owned(),
                    app_name: app.display_name.to_owned(),
                    resource: r,
                    fingerprint,
                    blockers,
                    requires_acknowledgement: review,
                    selected_by_default: !review && !blocked,
                    consequences,
                });
            }
        }
        Preview {
            id,
            created: Instant::now(),
            created_at_ms: prohori_core::now_utc_ms(),
            candidates,
            not_offered,
        }
    }

    /// Re-check an approved candidate immediately before it is moved.
    pub fn revalidate(&self, c: &Candidate) -> Result<Fingerprint, String> {
        let Some(previewed) = c.fingerprint else {
            return Err("it was not verifiable at preview time".into());
        };
        let det = self
            .detectors()
            .into_iter()
            .find(|d| {
                d.manifest().id == c.detector_id && d.manifest().version == c.detector_version
            })
            .ok_or("its detector changed since the preview")?;
        match self.probe.check(det.manifest().process_names) {
            ProcessCheck::NotRunning => {}
            ProcessCheck::Running(p) => {
                return Err(format!("{} is now running ({})", c.app_name, p.join(", ")));
            }
            ProcessCheck::Unavailable(why) => {
                return Err(format!("cannot confirm {} is closed: {why}", c.app_name));
            }
        }
        // Re-run the full classification so user rules and overlaps are re-checked too.
        let fresh = discover_classified(self.ctx, &self.policy)
            .into_iter()
            .filter(|a| a.detector_id == c.detector_id)
            .flat_map(|a| a.resources)
            .find(|r| r.path == c.resource.path)
            .ok_or("it is no longer detected")?;
        if fresh.classification != c.resource.classification || !offerable(&fresh) {
            return Err(format!(
                "its classification changed (now {})",
                fresh.classification.as_str().replace('_', " ")
            ));
        }
        let now = fingerprint(&c.resource.path).map_err(|e| match e {
            FingerprintError::Unsupported => "identity cannot be verified".to_owned(),
            FingerprintError::Incomplete => "parts of it can no longer be read".to_owned(),
            FingerprintError::Other(why) => why,
        })?;
        if now.identity != previewed.identity || !now.parent.same_object(&previewed.parent) {
            return Err("it was replaced or modified since the preview".into());
        }
        if now.logical_bytes != previewed.logical_bytes || now.file_count != previewed.file_count {
            return Err("its contents changed since the preview".into());
        }
        Ok(now)
    }
}

fn consequences(r: &Resource, app: &str) -> Vec<String> {
    let mut v = Vec::new();
    match r.classification {
        Classification::VerifiedDisposable => v.push(format!(
            "{app}'s documentation describes this as regenerated; {app} may recreate it when it next runs."
        )),
        _ => {
            v.push(r.evidence.summary.clone());
            v.push(format!("{app} may need to rebuild this, or you may lose what it holds. Review before approving."));
        }
    }
    v.push(
        "It is moved to Prohori's quarantine and can be restored until you delete it permanently."
            .into(),
    );
    v
}

#[derive(Debug)]
enum FingerprintError {
    Unsupported,
    Incomplete,
    Other(String),
}

/// Identity, parent identity and a complete read-only measurement.
fn fingerprint(path: &Path) -> Result<Fingerprint, FingerprintError> {
    let id = identity(path).map_err(|e| match e {
        QuarantineError::Unsupported => FingerprintError::Unsupported,
        other => FingerprintError::Other(other.to_string()),
    })?;
    let parent_path: PathBuf = path
        .parent()
        .map(Path::to_path_buf)
        .ok_or(FingerprintError::Other("no parent".into()))?;
    let parent = identity(&parent_path).map_err(|e| FingerprintError::Other(e.to_string()))?;
    let (logical_bytes, file_count) = match id.kind {
        EntryKind::Directory => {
            let root =
                validate_scan_root(path).map_err(|e| FingerprintError::Other(e.to_string()))?;
            if root.path != path {
                // A path that canonicalises elsewhere goes through a link.
                return Err(FingerprintError::Other(
                    "its path goes through a link".into(),
                ));
            }
            let opts = ScanOptions {
                concurrency: 2,
                stay_on_filesystem: true,
                top_files: 0,
                top_dirs: 0,
                max_recorded_issues: 100,
            };
            let rep = prohori_scanner::scan(&root, &opts, &CancelToken::new(), |_| {})
                .map_err(|e| FingerprintError::Other(e.to_string()))?;
            if rep.totals.symlinks > 0 || rep.totals.other_entries > 0 {
                return Err(FingerprintError::Other(
                    "it contains links or special files, which Prohori does not move".into(),
                ));
            }
            if rep.status != ScanStatus::Completed || rep.totals.issues > 0 {
                return Err(FingerprintError::Incomplete);
            }
            (rep.totals.logical_bytes, rep.totals.files)
        }
        _ => {
            let md = std::fs::symlink_metadata(path)
                .map_err(|e| FingerprintError::Other(e.to_string()))?;
            (md.len(), 1)
        }
    };
    Ok(Fingerprint {
        identity: id,
        parent,
        logical_bytes,
        file_count,
    })
}

/// A user's approval of specific preview items.
#[derive(Clone, Debug)]
pub struct Approval {
    pub preview_id: u64,
    pub items: Vec<u32>,
    /// Review-required items the user explicitly acknowledged.
    pub acknowledged: Vec<u32>,
    pub understands_quarantine_is_not_backup: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ApprovalError {
    WrongPreview,
    Expired,
    Empty,
    NotBackupUnacknowledged,
    UnknownItem(u32),
    Duplicate(u32),
    Blocked(u32),
    NeedsAcknowledgement(u32),
    NotOfferable(u32),
}

impl std::fmt::Display for ApprovalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WrongPreview => write!(
                f,
                "this approval does not belong to the current preview; review cleanup again"
            ),
            Self::Expired => write!(f, "the preview expired; review cleanup again"),
            Self::Empty => write!(f, "no items were approved"),
            Self::NotBackupUnacknowledged => write!(
                f,
                "you must confirm you understand quarantine is not a backup"
            ),
            Self::UnknownItem(i) => write!(f, "item {i} is not part of this preview"),
            Self::Duplicate(i) => write!(f, "item {i} was approved twice"),
            Self::Blocked(i) => write!(f, "item {i} is blocked and cannot be approved"),
            Self::NeedsAcknowledgement(i) => {
                write!(f, "item {i} needs your explicit review acknowledgement")
            }
            Self::NotOfferable(i) => write!(f, "item {i} is not eligible for cleanup"),
        }
    }
}

/// Validate an approval against its preview. Returns the approved candidates in preview order.
pub fn validate_approval<'p>(
    preview: &'p Preview,
    a: &Approval,
    now: Instant,
) -> Result<Vec<&'p Candidate>, ApprovalError> {
    if a.preview_id != preview.id {
        return Err(ApprovalError::WrongPreview);
    }
    if now.saturating_duration_since(preview.created) > PREVIEW_TTL {
        return Err(ApprovalError::Expired);
    }
    if a.items.is_empty() {
        return Err(ApprovalError::Empty);
    }
    if !a.understands_quarantine_is_not_backup {
        return Err(ApprovalError::NotBackupUnacknowledged);
    }
    let mut seen = HashSet::new();
    for &i in &a.items {
        if !seen.insert(i) {
            return Err(ApprovalError::Duplicate(i));
        }
        let c = preview
            .candidates
            .iter()
            .find(|c| c.id == i)
            .ok_or(ApprovalError::UnknownItem(i))?;
        if !offerable(&c.resource) {
            return Err(ApprovalError::NotOfferable(i));
        }
        if c.is_blocked() {
            return Err(ApprovalError::Blocked(i));
        }
        if c.requires_acknowledgement && !a.acknowledged.contains(&i) {
            return Err(ApprovalError::NeedsAcknowledgement(i));
        }
    }
    Ok(preview
        .candidates
        .iter()
        .filter(|c| seen.contains(&c.id))
        .collect())
}

#[cfg(test)]
mod tests;
