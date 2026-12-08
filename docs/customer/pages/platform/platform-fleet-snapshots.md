# Fleet snapshot schedules

## Purpose

Scheduled snapshots for VMs chosen by project or tag.

## How to get there

- Route: `/platform/fleet-snapshots`
- Search: press ⌘K (Ctrl+K) and type **Fleet Snapshots**

## What you can do

- Switch tabs or filter: Project/tag filters.
- Add schedule.
- Delete.

**If it is empty:** No fleet schedules yet.

**It worked when:** Schedule listed/enabled.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Snapshots](../infrastructure/snapshots.md)
- [Time Machine](platform-backups.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
