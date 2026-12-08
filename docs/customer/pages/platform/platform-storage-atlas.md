# Storage (Atlas)

## Purpose

VM storage provided by Atlas (Ceph, NFS or ZFS).

## How to get there

- Route: `/platform/storage-atlas`
- Search: press ⌘K (Ctrl+K) and type **Storage (Atlas)**

## What you can do

- Switch tabs or filter: Backend cards (Ceph/NFS/ZFS).
- New volume.
- Restore.

**If it is empty:** Atlas disabled / unreachable.

**It worked when:** Backend healthy; volume ops.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Storage (Storage)](platform-storage.md)
- [Time Machine](platform-backups.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
