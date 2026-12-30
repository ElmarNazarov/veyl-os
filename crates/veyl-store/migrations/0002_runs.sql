CREATE TABLE runs (
    id              TEXT PRIMARY KEY,
    chat_id         TEXT NOT NULL REFERENCES chats (id),
    prompt          TEXT NOT NULL,
    idempotency_key TEXT NOT NULL,
    state           TEXT NOT NULL,
    error           TEXT,
    started_at      INTEGER NOT NULL,
    ended_at        INTEGER,
    UNIQUE (chat_id, idempotency_key)
);

CREATE UNIQUE INDEX one_unfinished_run_per_chat ON runs (chat_id)
    WHERE state NOT IN ('completed', 'failed', 'cancelled', 'interrupted');
