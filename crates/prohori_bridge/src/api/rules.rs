//! User rules (ADR-0014): protect a path, or put a folder up for review.

use crate::engine;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserRuleKindDto {
    /// Never offer anything at, under, or containing this path.
    Protect,
    /// Offer this folder as a low-risk "needs review" item.
    Review,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserRuleDto {
    pub id: i64,
    pub path: String,
    pub kind: UserRuleKindDto,
    pub note: String,
    pub created_at_ms: i64,
}

pub fn list_user_rules() -> anyhow::Result<Vec<UserRuleDto>> {
    engine::get()?.list_user_rules()
}

/// Validates and stores a rule. Review rules that are unsafe are refused with a reason.
pub fn add_user_rule(
    path: String,
    kind: UserRuleKindDto,
    note: String,
) -> anyhow::Result<UserRuleDto> {
    engine::get()?.add_user_rule(&path, kind, &note, None)
}

pub fn delete_user_rule(id: i64) -> anyhow::Result<()> {
    engine::get()?.delete_user_rule(id)
}
