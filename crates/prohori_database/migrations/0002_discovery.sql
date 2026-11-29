-- Application discovery history. Metadata only; never file contents.
CREATE TABLE discovery_runs (
    id               INTEGER PRIMARY KEY,
    status           TEXT    NOT NULL
                     CHECK (status IN ('running','completed','cancelled','failed','interrupted')),
    os               TEXT    NOT NULL,
    started_at_ms    INTEGER NOT NULL,
    finished_at_ms   INTEGER,
    duration_ms      INTEGER,
    error_message    TEXT,
    engine_version   TEXT    NOT NULL
);
CREATE INDEX idx_discovery_runs_started ON discovery_runs (started_at_ms DESC);

CREATE TABLE discovered_apps (
    id               INTEGER PRIMARY KEY,
    run_id           INTEGER NOT NULL REFERENCES discovery_runs (id) ON DELETE CASCADE,
    position         INTEGER NOT NULL,
    detector_id      TEXT    NOT NULL,
    display_name     TEXT    NOT NULL,
    detector_version TEXT    NOT NULL,
    confidence       TEXT    NOT NULL CHECK (confidence IN ('low','medium','high')),
    app_versions     TEXT    NOT NULL,   -- newline-separated
    notes            TEXT    NOT NULL,   -- newline-separated
    UNIQUE (run_id, detector_id)
);

CREATE TABLE discovered_locations (
    id               INTEGER PRIMARY KEY,
    app_id           INTEGER NOT NULL REFERENCES discovered_apps (id) ON DELETE CASCADE,
    position         INTEGER NOT NULL,
    label            TEXT    NOT NULL,
    path             TEXT    NOT NULL,
    status           TEXT    NOT NULL CHECK (status IN ('present','missing','not_inspected','inaccessible')),
    detail           TEXT
);

CREATE TABLE discovered_resources (
    id               INTEGER PRIMARY KEY,
    app_id           INTEGER NOT NULL REFERENCES discovered_apps (id) ON DELETE CASCADE,
    position         INTEGER NOT NULL,
    path             TEXT    NOT NULL,
    kind             TEXT    NOT NULL CHECK (kind IN ('file','directory','symlink','other')),
    category         TEXT    NOT NULL,
    classification   TEXT    NOT NULL
                     CHECK (classification IN ('protected','unknown','review_required','verified_disposable')),
    risk             TEXT    NOT NULL CHECK (risk IN ('low','medium','high','critical')),
    confidence       TEXT    NOT NULL CHECK (confidence IN ('low','medium','high')),
    evidence_kind    TEXT    NOT NULL,
    evidence_summary TEXT    NOT NULL,
    source_url       TEXT,
    policy_notes     TEXT    NOT NULL,   -- newline-separated
    logical_bytes    INTEGER NOT NULL,
    allocated_bytes  INTEGER,
    file_count       INTEGER NOT NULL,
    measured_complete INTEGER NOT NULL CHECK (measured_complete IN (0,1))
);
CREATE INDEX idx_discovered_resources_app ON discovered_resources (app_id);
