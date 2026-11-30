-- Local settings (schedules, preferences) and user-defined rules.
CREATE TABLE app_settings (
    key           TEXT    PRIMARY KEY,
    value         TEXT    NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

-- User rules can only protect, or put a folder up for review. There is no
-- "disposable" kind (ADR-0014).
CREATE TABLE user_rules (
    id            INTEGER PRIMARY KEY,
    path          TEXT    NOT NULL,
    kind          TEXT    NOT NULL CHECK (kind IN ('protect','review')),
    note          TEXT    NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    UNIQUE (path, kind)
);
