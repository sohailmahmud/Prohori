//! Classification vocabulary shared by detectors, the classifier, storage and UI.
//!
//! Safety invariant (enforced by `prohori_classifier`, tested there):
//! only [`Classification::VerifiedDisposable`] can ever be cleanup-eligible.

use std::path::PathBuf;

use crate::EntryKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Classification {
    /// Credentials, user/project data, sessions, configuration, models, databases.
    Protected,
    /// Ownership or purpose not established. Inspection only.
    Unknown,
    /// Possibly regenerable, impact uncertain. Explicit review and approval required.
    ReviewRequired,
    /// A detector verified from documented evidence that it is regenerable.
    VerifiedDisposable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Confidence {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResourceCategory {
    Credentials,
    Configuration,
    /// AI conversations, transcripts, prompt history, session state, memory.
    AiSessions,
    /// User-authored or user-supplied content (plans, uploads, snapshots).
    UserContent,
    Extensions,
    /// Local AI models (Ollama, LM Studio). Never offered for cleanup.
    AiModels,
    Installation,
    Logs,
    Cache,
    ApplicationState,
    /// A folder the user chose with a review rule.
    UserSelected,
    Unrecognized,
}

/// Where a classification's justification comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EvidenceKind {
    /// The tool vendor's own documentation.
    OfficialDocumentation,
    /// Forum posts, issues or third-party write-ups. Never enough for "disposable".
    CommunityReport,
    /// Prohori's own conservative policy (e.g. "undocumented ⇒ unknown").
    ProhoriPolicy,
    /// A rule the user added (review-only or protect; never disposable).
    UserRule,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub kind: EvidenceKind,
    pub summary: String,
    pub source_url: Option<String>,
}

/// One classified location on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    pub path: PathBuf,
    pub kind: EntryKind,
    pub category: ResourceCategory,
    pub classification: Classification,
    pub risk: RiskLevel,
    pub confidence: Confidence,
    pub evidence: Evidence,
    /// Notes added by the classifier when it overrode the detector.
    pub policy_notes: Vec<String>,
}

impl Resource {
    /// The single source of truth for cleanup eligibility.
    pub fn cleanup_eligible(&self) -> bool {
        self.classification == Classification::VerifiedDisposable
    }
}

macro_rules! str_enum {
    ($t:ty { $($v:ident => $s:literal),+ $(,)? }) => {
        impl $t {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$v => $s),+ }
            }
            pub fn parse(s: &str) -> Option<Self> {
                match s { $($s => Some(Self::$v),)+ _ => None }
            }
            pub const ALL: &'static [Self] = &[$(Self::$v),+];
        }
    };
}

str_enum!(Classification {
    Protected => "protected",
    Unknown => "unknown",
    ReviewRequired => "review_required",
    VerifiedDisposable => "verified_disposable",
});
str_enum!(RiskLevel { Low => "low", Medium => "medium", High => "high", Critical => "critical" });
str_enum!(Confidence { Low => "low", Medium => "medium", High => "high" });
str_enum!(ResourceCategory {
    Credentials => "credentials",
    Configuration => "configuration",
    AiSessions => "ai_sessions",
    UserContent => "user_content",
    Extensions => "extensions",
    AiModels => "ai_models",
    Installation => "installation",
    Logs => "logs",
    Cache => "cache",
    ApplicationState => "application_state",
    UserSelected => "user_selected",
    Unrecognized => "unrecognized",
});
str_enum!(EvidenceKind {
    OfficialDocumentation => "official_documentation",
    CommunityReport => "community_report",
    ProhoriPolicy => "prohori_policy",
    UserRule => "user_rule",
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_forms_round_trip() {
        for c in Classification::ALL {
            assert_eq!(Classification::parse(c.as_str()), Some(*c));
        }
        for c in RiskLevel::ALL {
            assert_eq!(RiskLevel::parse(c.as_str()), Some(*c));
        }
        for c in Confidence::ALL {
            assert_eq!(Confidence::parse(c.as_str()), Some(*c));
        }
        for c in ResourceCategory::ALL {
            assert_eq!(ResourceCategory::parse(c.as_str()), Some(*c));
        }
        for c in EvidenceKind::ALL {
            assert_eq!(EvidenceKind::parse(c.as_str()), Some(*c));
        }
    }

    #[test]
    fn only_verified_disposable_is_eligible() {
        for c in Classification::ALL {
            let r = Resource {
                path: "/x".into(),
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
            };
            assert_eq!(
                r.cleanup_eligible(),
                *c == Classification::VerifiedDisposable
            );
        }
    }
}
