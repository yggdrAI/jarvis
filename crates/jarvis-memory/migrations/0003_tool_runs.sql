-- The audit log of everything JARVIS did, or was asked to do, on this computer.
-- It holds no results, and outlives the chats and devices it refers to.
CREATE TABLE tool_runs (
    id           TEXT    NOT NULL PRIMARY KEY,
    tool         TEXT    NOT NULL,
    summary      TEXT    NOT NULL,
    risk         TEXT    NOT NULL CHECK (risk IN ('read_only', 'reversible', 'destructive')),
    origin       TEXT    NOT NULL CHECK (origin IN ('model', 'user')),
    requested_by TEXT,
    -- The device that approved or denied it, if it needed approval.
    decided_by   TEXT,
    -- The reply it was part of.
    message_id   TEXT,
    status       TEXT    NOT NULL CHECK (status IN ('pending', 'running', 'done', 'failed',
                                                    'denied', 'expired', 'cancelled')),
    error        TEXT,
    created_at   INTEGER NOT NULL,
    finished_at  INTEGER
) STRICT;

CREATE INDEX tool_runs_by_time ON tool_runs (created_at DESC);
CREATE INDEX tool_runs_by_message ON tool_runs (message_id) WHERE message_id IS NOT NULL;
