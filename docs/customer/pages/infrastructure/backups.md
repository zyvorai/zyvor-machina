# Backups (Snapshot Backups)

## Purpose

Back up VMs, on demand or on a schedule, and verify the checksums.

## How to get there

- Route: `/backups`
- Search: press ⌘K (Ctrl+K) and type **Snapshot Backups**

## What you can do

- New Backup.
- Scheduled Backup.
- Verify checksums.

**If it is empty:** No backups.

**It worked when:** Backup completed/verified.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Time Machine](../platform/platform-backups.md)
- [Snapshots](snapshots.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
