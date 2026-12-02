//! Rules the user adds. They can only protect data or put a folder up for
//! *review*; no rule can mark anything verified-disposable (ADR-0014).

use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UserRuleKind {
    /// Everything at or under the path, and anything containing it, is Protected.
    Protect,
    /// Offer this folder as a low-risk "needs review" item (still per-item acknowledged).
    Review,
}

impl UserRuleKind {
    pub fn as_str(self) -> &'static str {
        match self {
            UserRuleKind::Protect => "protect",
            UserRuleKind::Review => "review",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "protect" => Some(UserRuleKind::Protect),
            "review" => Some(UserRuleKind::Review),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserRule {
    pub id: i64,
    pub path: PathBuf,
    pub kind: UserRuleKind,
    pub note: String,
    pub created_at_ms: i64,
}
