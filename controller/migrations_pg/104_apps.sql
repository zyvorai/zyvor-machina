-- Apps: containers kept running across hosts. A row in app_copies is a wanted container and the CPU and
-- memory it reserves on its host.
CREATE TABLE IF NOT EXISTS apps (
    id UUID PRIMARY KEY,
    project TEXT NOT NULL,
    name TEXT NOT NULL,
    spec_json TEXT NOT NULL,
    replicas BIGINT NOT NULL,
    cpu_millis BIGINT NOT NULL,
    memory_mib BIGINT NOT NULL,
    generation BIGINT NOT NULL DEFAULT 1,
    status_message TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (to_char((now() AT TIME ZONE 'utc'), 'YYYY-MM-DD HH24:MI:SS')),
    updated_at TEXT NOT NULL DEFAULT (to_char((now() AT TIME ZONE 'utc'), 'YYYY-MM-DD HH24:MI:SS')),
    UNIQUE (project, name)
);
CREATE TABLE IF NOT EXISTS app_copies (
    id UUID PRIMARY KEY,
    app_id UUID NOT NULL REFERENCES apps(id) ON DELETE CASCADE,
    host_id UUID NOT NULL REFERENCES hosts(id) ON DELETE CASCADE,
    generation BIGINT NOT NULL,
    spec_json TEXT NOT NULL,
    cpu_millis BIGINT NOT NULL,
    memory_mib BIGINT NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending',
    attempts BIGINT NOT NULL DEFAULT 0,
    next_retry_at BIGINT NOT NULL DEFAULT 0,
    last_seen_at BIGINT NOT NULL DEFAULT 0,
    running_since BIGINT NOT NULL DEFAULT 0,
    last_error TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (to_char((now() AT TIME ZONE 'utc'), 'YYYY-MM-DD HH24:MI:SS'))
);
CREATE INDEX IF NOT EXISTS idx_app_copies_app ON app_copies(app_id);
CREATE INDEX IF NOT EXISTS idx_app_copies_host ON app_copies(host_id);
-- This database's identity on the hosts.
CREATE TABLE IF NOT EXISTS app_owner (
    id BIGINT NOT NULL PRIMARY KEY CHECK(id = 1),
    owner TEXT NOT NULL
);
