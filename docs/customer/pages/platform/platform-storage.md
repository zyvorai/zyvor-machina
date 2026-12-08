# Storage

## Purpose

Disks, pools, tiers and backup targets across hosts.

## How to get there

- Route: `/platform/storage`
- Search: press ⌘K (Ctrl+K) and type **Storage**

## What you can do

- Switch tabs or filter: Disks / Pools / Tiers / Backup SLA.
- Sync hosts.
- Add pool.
- New volume.
- Delete.

**If it is empty:** No storage pools → import/add.

**It worked when:** Pool active; volume created.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Storage pools](../infrastructure/storage.md)
- [Storage (Atlas)](platform-storage-atlas.md)
- [Storage Tiers](platform-storage-tiers.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
