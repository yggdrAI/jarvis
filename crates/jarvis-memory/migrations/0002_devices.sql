-- Clients allowed to use the API. Only hashes of their tokens are kept.
CREATE TABLE devices (
    id           TEXT    NOT NULL PRIMARY KEY,
    name         TEXT    NOT NULL,
    token_hash   TEXT    NOT NULL UNIQUE,
    created_at   INTEGER NOT NULL,
    last_used_at INTEGER NOT NULL,
    expires_at   INTEGER NOT NULL
) STRICT;

-- The one pairing code that can be used now, if any.
CREATE TABLE pairing_code (
    slot       INTEGER NOT NULL PRIMARY KEY CHECK (slot = 1),
    code_hash  TEXT    NOT NULL,
    expires_at INTEGER NOT NULL,
    attempts   INTEGER NOT NULL DEFAULT 0
) STRICT;
