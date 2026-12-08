# Volume Snapshots

## Purpose

Take and delete point-in-time copies of volumes.

## How to get there

- Route: `/fleet-cloud/volume-snapshots`
- Search: press ⌘K (Ctrl+K) and type **Volume Snapshots**

## What you can do

- Create snapshot.
- Delete.
- Refresh.

**If it is empty:** No snapshots.

**It worked when:** Snapshot listed.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Volumes](fleet-cloud-volumes.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
