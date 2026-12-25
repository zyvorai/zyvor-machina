-- Undo: how to put a VM back after a risky change.
CREATE TABLE IF NOT EXISTS vm_undo_entries (
    id UUID PRIMARY KEY,
    vm_id UUID NOT NULL REFERENCES vms(id) ON DELETE CASCADE,
    action TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    detail TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL DEFAULT (to_char((now() AT TIME ZONE 'utc'), 'YYYY-MM-DD HH24:MI:SS')),
    used_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_vm_undo_vm ON vm_undo_entries(vm_id, created_at);
