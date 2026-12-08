# Snapshots

## Purpose

Create, revert to and delete VM snapshots.

## How to get there

- Route: `/snapshots`
- Search: press ⌘K (Ctrl+K) and type **Snapshots**

## What you can do

- Switch tabs or filter: Per-VM.
- Create.
- Revert.
- Delete.
- Refresh.

**If it is empty:** No snapshots.

**It worked when:** Snapshot listed; revert OK.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Virtual Machines](../core/vms.md)
- [Fleet snapshot schedules](../platform/platform-fleet-snapshots.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
