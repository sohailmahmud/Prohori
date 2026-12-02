use std::path::PathBuf;

use prohori_core::{ProhoriError, Result, UserRule, UserRuleKind, now_utc_ms};
use rusqlite::{OptionalExtension, params};

use crate::{Database, db_err};

impl Database {
    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        self.conn()
            .query_row(
                "SELECT value FROM app_settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn()
            .execute(
                "INSERT INTO app_settings (key, value, updated_at_ms) VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at_ms = excluded.updated_at_ms",
                params![key, value, now_utc_ms()],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn list_user_rules(&self) -> Result<Vec<UserRule>> {
        let mut stmt = self
            .conn()
            .prepare("SELECT id, path, kind, note, created_at_ms FROM user_rules ORDER BY id")
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            })
            .map_err(db_err)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(db_err)?;
        rows.into_iter()
            .map(|(id, path, kind, note, created_at_ms)| {
                Ok(UserRule {
                    id,
                    path: PathBuf::from(path),
                    // CHECK guarantees a valid kind; fall back to the safer one.
                    kind: UserRuleKind::parse(&kind).unwrap_or(UserRuleKind::Protect),
                    note,
                    created_at_ms,
                })
            })
            .collect()
    }

    pub fn add_user_rule(&self, path: &str, kind: UserRuleKind, note: &str) -> Result<i64> {
        self.conn()
            .execute(
                "INSERT INTO user_rules (path, kind, note, created_at_ms) VALUES (?1, ?2, ?3, ?4)",
                params![path, kind.as_str(), note, now_utc_ms()],
            )
            .map_err(|e| match e {
                rusqlite::Error::SqliteFailure(f, _)
                    if f.code == rusqlite::ErrorCode::ConstraintViolation =>
                {
                    ProhoriError::InvalidOptions("an identical rule already exists".into())
                }
                other => db_err(other),
            })?;
        Ok(self.conn().last_insert_rowid())
    }

    pub fn delete_user_rule(&self, id: i64) -> Result<()> {
        let n = self
            .conn()
            .execute("DELETE FROM user_rules WHERE id = ?1", params![id])
            .map_err(db_err)?;
        if n == 1 {
            Ok(())
        } else {
            Err(ProhoriError::NotFound(format!("rule {id}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_upsert() {
        let db = Database::open_in_memory().expect("db");
        assert_eq!(db.get_setting("k").expect("get"), None);
        db.set_setting("k", "1").expect("set");
        db.set_setting("k", "2").expect("set");
        assert_eq!(db.get_setting("k").expect("get").as_deref(), Some("2"));
    }

    #[test]
    fn rules_round_trip_and_reject_duplicates_and_unknown_kinds() {
        let db = Database::open_in_memory().expect("db");
        let id = db
            .add_user_rule("/h/old-builds", UserRuleKind::Review, "old")
            .expect("add");
        db.add_user_rule("/h/old-builds", UserRuleKind::Protect, "")
            .expect("other kind ok");
        assert!(
            db.add_user_rule("/h/old-builds", UserRuleKind::Review, "")
                .is_err()
        );
        let rules = db.list_user_rules().expect("list");
        assert_eq!(rules.len(), 2);
        assert_eq!(
            (rules[0].kind, rules[0].note.as_str()),
            (UserRuleKind::Review, "old")
        );
        let bad = db.conn().execute(
            "INSERT INTO user_rules (path, kind, created_at_ms) VALUES ('/x', 'disposable', 0)",
            [],
        );
        assert!(bad.is_err(), "schema refuses a disposable rule kind");
        db.delete_user_rule(id).expect("delete");
        assert!(db.delete_user_rule(id).is_err());
    }
}
