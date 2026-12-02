//! SQLite metadata store for Prohori.
//!
//! Holds scan history only. Nothing in this database can authorise a
//! filesystem change: later cleanup phases must revalidate against the live
//! filesystem before any mutation.

mod cleanup;
mod discovery;
mod history;
mod migrations;
mod scans;
mod settings;

use std::path::Path;

use prohori_core::{ProhoriError, Result};
use rusqlite::Connection;

pub use cleanup::{CleanupItemRow, CleanupItemState, CleanupOperationState, NewCleanupItem};
pub use discovery::DiscoveryRunRow;
pub use history::{HistoryPoint, RootPoint, RootSeries};
pub use migrations::{LATEST_VERSION, current_version};
pub use scans::{ScanSessionRow, load_report};

/// An open, migrated database.
pub struct Database {
    conn: Connection,
}

pub(crate) fn db_err(e: rusqlite::Error) -> ProhoriError {
    ProhoriError::Database(e.to_string())
}

impl Database {
    /// Open (creating if necessary) the database at `path` and apply migrations.
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path).map_err(db_err)?;
        // WAL suits a single local writer with concurrent readers (UI history
        // queries while a scan is persisting). The file is user-local, never shared.
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(db_err)?;
        Self::init(conn)
    }

    /// In-memory database, for tests.
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory().map_err(db_err)?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(db_err)?;
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(db_err)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(db_err)?;
        migrations::apply(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub(crate) fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }
}
