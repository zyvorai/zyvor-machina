-- Apps: containers kept running across hosts. A row in app_copies is a wanted container and the CPU and
-- memory it reserves on its host.
CREATE TABLE IF NOT EXISTS apps (
    id TEXT NOT NULL PRIMARY KEY CHECK(length(id) = 16),
    project TEXT NOT NULL,
    name TEXT NOT NULL,
    spec_json TEXT NOT NULL,
    replicas INTEGER NOT NULL,
    cpu_millis INTEGER NOT NULL,
    memory_mib INTEGER NOT NULL,
    generation INTEGER NOT NULL DEFAULT 1,
    status_message TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (project, name)
);
CREATE TABLE IF NOT EXISTS app_copies (
    id TEXT NOT NULL PRIMARY KEY CHECK(length(id) = 16),
    app_id TEXT NOT NULL REFERENCES apps(id) ON DELETE CASCADE,
    host_id TEXT NOT NULL REFERENCES hosts(id) ON DELETE CASCADE,
    generation INTEGER NOT NULL,
    spec_json TEXT NOT NULL,
    cpu_millis INTEGER NOT NULL,
    memory_mib INTEGER NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending',
    attempts INTEGER NOT NULL DEFAULT 0,
    next_retry_at INTEGER NOT NULL DEFAULT 0,
    last_seen_at INTEGER NOT NULL DEFAULT 0,
    running_since INTEGER NOT NULL DEFAULT 0,
    last_error TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX IF NOT EXISTS idx_app_copies_app ON app_copies(app_id);
CREATE INDEX IF NOT EXISTS idx_app_copies_host ON app_copies(host_id);
-- This database's identity on the hosts.
CREATE TABLE IF NOT EXISTS app_owner (
    id INTEGER NOT NULL PRIMARY KEY CHECK(id = 1),
    owner TEXT NOT NULL
);
