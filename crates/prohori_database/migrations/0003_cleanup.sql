-- Cleanup operation journal and quarantine state.
-- Filesystem moves and SQLite are not one transaction: every step is written
-- before it happens, and the engine reconciles against the filesystem at start.
CREATE TABLE cleanup_operations (
    id                    INTEGER PRIMARY KEY,
    state                 TEXT    NOT NULL CHECK (state IN (
                              'pending','validating','executing','verifying','completed',
                              'failed','partially_completed','cancelled','recovery_required')),
    created_at_ms         INTEGER NOT NULL,
    finished_at_ms        INTEGER,
    preview_created_at_ms INTEGER NOT NULL,
    engine_version        TEXT    NOT NULL,
    error_message         TEXT
);

CREATE TABLE cleanup_items (
    id                INTEGER PRIMARY KEY,
    operation_id      INTEGER NOT NULL REFERENCES cleanup_operations (id) ON DELETE CASCADE,
    position          INTEGER NOT NULL,
    original_path     TEXT    NOT NULL,
    app_name          TEXT    NOT NULL,
    detector_id       TEXT    NOT NULL,
    detector_version  TEXT    NOT NULL,
    -- Protected and Unknown resources can never be part of a cleanup.
    classification    TEXT    NOT NULL CHECK (classification IN ('verified_disposable','review_required')),
    category          TEXT    NOT NULL,
    kind              TEXT    NOT NULL CHECK (kind IN ('file','directory')),
    acknowledged      INTEGER NOT NULL CHECK (acknowledged IN (0,1)),
    identity_device   INTEGER NOT NULL,
    identity_inode    INTEGER NOT NULL,
    identity_mtime_ns INTEGER NOT NULL,
    parent_device     INTEGER NOT NULL,
    parent_inode      INTEGER NOT NULL,
    logical_bytes     INTEGER NOT NULL,
    file_count        INTEGER NOT NULL,
    state             TEXT    NOT NULL CHECK (state IN (
                          'pending','validating','executing','verifying','quarantined','skipped',
                          'failed','recovery_required','restoring','restored','purging','purged')),
    detail            TEXT,
    quarantine_slot   TEXT,
    quarantined_at_ms INTEGER,
    restore_target    TEXT,
    restored_at_ms    INTEGER,
    purged_at_ms      INTEGER,
    updated_at_ms     INTEGER NOT NULL,
    UNIQUE (operation_id, position)
);
CREATE INDEX idx_cleanup_items_state ON cleanup_items (state);
CREATE INDEX idx_cleanup_items_operation ON cleanup_items (operation_id);
