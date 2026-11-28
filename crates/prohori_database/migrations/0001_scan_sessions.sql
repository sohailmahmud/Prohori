-- Scan history. Metadata only: no file contents are ever stored.
CREATE TABLE scan_sessions (
    id               INTEGER PRIMARY KEY,
    root_path        TEXT    NOT NULL,
    status           TEXT    NOT NULL
                     CHECK (status IN ('running','completed','cancelled','failed','interrupted')),
    started_at_ms    INTEGER NOT NULL,   -- UTC, ms since Unix epoch
    finished_at_ms   INTEGER,
    duration_ms      INTEGER,
    files            INTEGER NOT NULL DEFAULT 0,
    directories      INTEGER NOT NULL DEFAULT 0,
    symlinks         INTEGER NOT NULL DEFAULT 0,
    other_entries    INTEGER NOT NULL DEFAULT 0,
    logical_bytes    INTEGER NOT NULL DEFAULT 0,
    allocated_bytes  INTEGER,             -- NULL when the platform does not report it
    hardlink_duplicates INTEGER NOT NULL DEFAULT 0,
    issue_count      INTEGER NOT NULL DEFAULT 0,
    error_message    TEXT,
    engine_version   TEXT    NOT NULL
);
CREATE INDEX idx_scan_sessions_started ON scan_sessions (started_at_ms DESC);
CREATE INDEX idx_scan_sessions_status  ON scan_sessions (status);

CREATE TABLE scan_entries (
    id               INTEGER PRIMARY KEY,
    session_id       INTEGER NOT NULL REFERENCES scan_sessions (id) ON DELETE CASCADE,
    list             TEXT    NOT NULL CHECK (list IN ('root_child','top_file','top_dir')),
    rank             INTEGER NOT NULL,
    path             TEXT    NOT NULL,
    kind             TEXT    NOT NULL CHECK (kind IN ('file','directory','symlink','other')),
    logical_bytes    INTEGER NOT NULL,
    allocated_bytes  INTEGER,
    file_count       INTEGER NOT NULL,
    complete         INTEGER NOT NULL CHECK (complete IN (0,1)),
    UNIQUE (session_id, list, rank)
);

CREATE TABLE scan_issues (
    id               INTEGER PRIMARY KEY,
    session_id       INTEGER NOT NULL REFERENCES scan_sessions (id) ON DELETE CASCADE,
    kind             TEXT    NOT NULL,
    path             TEXT    NOT NULL,
    message          TEXT    NOT NULL
);
CREATE INDEX idx_scan_issues_session ON scan_issues (session_id);
