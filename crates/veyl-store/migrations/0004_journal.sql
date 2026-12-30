CREATE TABLE journal (
    id         TEXT PRIMARY KEY,
    run_id     TEXT REFERENCES runs (id),
    action     TEXT NOT NULL,
    state      TEXT NOT NULL,
    error      TEXT,
    undo       TEXT,
    created_at INTEGER NOT NULL
);
