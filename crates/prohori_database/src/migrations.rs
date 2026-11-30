use prohori_core::{ProhoriError, Result};
use rusqlite::Connection;

use crate::db_err;

/// Ordered, append-only list of migrations. Never edit a released migration.
const MIGRATIONS: &[(i64, &str, &str)] = &[
    (
        1,
        "scan_sessions",
        include_str!("../migrations/0001_scan_sessions.sql"),
    ),
    (
        2,
        "discovery",
        include_str!("../migrations/0002_discovery.sql"),
    ),
    (3, "cleanup", include_str!("../migrations/0003_cleanup.sql")),
    (
        4,
        "settings_and_rules",
        include_str!("../migrations/0004_settings_and_rules.sql"),
    ),
];

pub const LATEST_VERSION: i64 = 4;

pub fn current_version(conn: &Connection) -> Result<i64> {
    conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )
    .map_err(db_err)
}

pub(crate) fn apply(conn: &mut Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
             version       INTEGER PRIMARY KEY,
             name          TEXT    NOT NULL,
             applied_at_ms INTEGER NOT NULL
         );",
    )
    .map_err(db_err)?;
    let current = current_version(conn)?;
    if current > LATEST_VERSION {
        return Err(ProhoriError::Database(format!(
            "database schema v{current} is newer than this build supports (v{LATEST_VERSION})"
        )));
    }
    for (version, name, sql) in MIGRATIONS.iter().filter(|(v, _, _)| *v > current) {
        let tx = conn.transaction().map_err(db_err)?;
        tx.execute_batch(sql).map_err(db_err)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, name, applied_at_ms) VALUES (?1, ?2, ?3)",
            rusqlite::params![version, name, prohori_core::now_utc_ms()],
        )
        .map_err(db_err)?;
        tx.commit().map_err(db_err)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::Database;

    #[test]
    fn migrates_to_latest_and_is_idempotent() {
        let dir = tempfile::tempdir().expect("tempdir");
        let p = dir.path().join("p.db");
        let db = Database::open(&p).expect("open");
        assert_eq!(
            super::current_version(db.conn()).expect("v"),
            super::LATEST_VERSION
        );
        drop(db);
        let db = Database::open(&p).expect("reopen");
        assert_eq!(
            super::current_version(db.conn()).expect("v"),
            super::LATEST_VERSION
        );
    }

    #[test]
    fn foreign_keys_enabled() {
        let db = Database::open_in_memory().expect("open");
        let on: i64 = db
            .conn()
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .expect("pragma");
        assert_eq!(on, 1);
        let err = db.conn().execute(
            "INSERT INTO scan_issues (session_id, kind, path, message) VALUES (999, 'io', '/x', '')",
            [],
        );
        assert!(err.is_err(), "orphan row must be rejected");
    }

    #[test]
    fn migrations_are_contiguous() {
        for (i, (v, _, _)) in super::MIGRATIONS.iter().enumerate() {
            assert_eq!(*v, i as i64 + 1);
        }
        assert_eq!(super::MIGRATIONS.len() as i64, super::LATEST_VERSION);
    }

    #[test]
    fn upgrades_a_v1_database() {
        let dir = tempfile::tempdir().expect("tempdir");
        let p = dir.path().join("p.db");
        {
            let conn = rusqlite::Connection::open(&p).expect("open");
            conn.execute_batch(
                "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL, applied_at_ms INTEGER NOT NULL);",
            )
            .expect("create");
            conn.execute_batch(super::MIGRATIONS[0].2).expect("v1");
            conn.execute(
                "INSERT INTO schema_migrations VALUES (1, 'scan_sessions', 0)",
                [],
            )
            .expect("insert");
            conn.execute(
                "INSERT INTO scan_sessions (root_path, status, started_at_ms, engine_version) VALUES ('/r', 'completed', 1, '0.1.0')",
                [],
            )
            .expect("row");
        }
        let db = Database::open(&p).expect("upgrade");
        assert_eq!(
            super::current_version(db.conn()).expect("v"),
            super::LATEST_VERSION
        );
        assert_eq!(
            db.list_scans(10).expect("list").len(),
            1,
            "v1 data preserved"
        );
    }

    #[test]
    fn refuses_newer_schema() {
        let dir = tempfile::tempdir().expect("tempdir");
        let p = dir.path().join("p.db");
        let db = Database::open(&p).expect("open");
        db.conn()
            .execute(
                "INSERT INTO schema_migrations (version, name, applied_at_ms) VALUES (99, 'future', 0)",
                [],
            )
            .expect("insert");
        drop(db);
        assert!(Database::open(&p).is_err());
    }
}
