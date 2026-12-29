-- Times are Unix milliseconds. IDs are lowercase hyphenated UUIDs.

CREATE TABLE conversations (
    id         TEXT    NOT NULL PRIMARY KEY,
    title      TEXT    NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

CREATE INDEX conversations_by_recency ON conversations (updated_at DESC);

CREATE TABLE messages (
    id                TEXT    NOT NULL PRIMARY KEY,
    conversation_id   TEXT    NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    -- Order within the conversation. Timestamps can tie or go backwards.
    position          INTEGER NOT NULL,
    role              TEXT    NOT NULL CHECK (role IN ('user', 'assistant')),
    content           TEXT    NOT NULL,
    thinking          TEXT,
    thinking_ms       INTEGER,
    status            TEXT    NOT NULL CHECK (status IN ('streaming', 'done', 'stopped', 'error')),
    error             TEXT,
    cut_off           INTEGER NOT NULL DEFAULT 0 CHECK (cut_off IN (0, 1)),
    output_tokens     INTEGER,
    tokens_per_second REAL,
    created_at        INTEGER NOT NULL,
    -- Also the index that reads a conversation in order.
    UNIQUE (conversation_id, position)
) STRICT;
