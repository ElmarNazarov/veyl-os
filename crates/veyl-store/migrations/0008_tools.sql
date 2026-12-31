CREATE TABLE tool_servers (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE COLLATE NOCASE,
    agents     TEXT NOT NULL,
    enabled    INTEGER NOT NULL,
    ask        INTEGER NOT NULL,
    command    TEXT NOT NULL,
    address    TEXT,
    -- Names only. The values are in the keyring.
    secrets    TEXT NOT NULL
);

CREATE TABLE plugins (
    id         TEXT PRIMARY KEY,
    agent      TEXT NOT NULL,
    name       TEXT NOT NULL,
    market     TEXT NOT NULL,
    source     TEXT NOT NULL,
    version    TEXT NOT NULL,
    enabled    INTEGER NOT NULL,
    ask        INTEGER NOT NULL,
    contents   TEXT NOT NULL,
    secrets    TEXT NOT NULL,
    UNIQUE (agent, name, market)
);
