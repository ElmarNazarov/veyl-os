CREATE TABLE projects (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    path       TEXT NOT NULL,
    archived   INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);

-- An archived project does not block a new one in the same folder.
CREATE UNIQUE INDEX one_active_project_per_path ON projects (path) WHERE archived = 0;

CREATE TABLE chats (
    id            TEXT PRIMARY KEY,
    project_id    TEXT REFERENCES projects (id),
    title         TEXT NOT NULL,
    agent_session TEXT,
    updated_at    INTEGER NOT NULL
);

CREATE TABLE messages (
    id         TEXT PRIMARY KEY,
    chat_id    TEXT NOT NULL REFERENCES chats (id),
    run_id     TEXT,
    seq        INTEGER NOT NULL,
    role       TEXT NOT NULL,
    text       TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (chat_id, seq)
);
