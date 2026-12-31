CREATE TABLE agents (
    id         TEXT PRIMARY KEY,
    kind       TEXT NOT NULL,
    name       TEXT NOT NULL,
    sign       TEXT NOT NULL,
    enabled    INTEGER NOT NULL DEFAULT 1,
    removed    INTEGER NOT NULL DEFAULT 0,
    address    TEXT,
    account    TEXT,
    command    TEXT NOT NULL DEFAULT '[]',
    model      TEXT
);

-- Their identifiers are the provider names that chats already hold.
INSERT INTO agents (id, kind, name, sign) VALUES
    ('claude', 'claude', 'Claude', 'ring'),
    ('codex', 'codex', 'Codex', 'square');

ALTER TABLE chats RENAME COLUMN provider TO agent_id;
