-- Changes the assistant has proposed and that wait for the requester to confirm them.
CREATE TABLE IF NOT EXISTS assistant_plans (
    id TEXT NOT NULL PRIMARY KEY CHECK(length(id) = 16),
    username TEXT NOT NULL,
    steps TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    expires_at INTEGER NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
