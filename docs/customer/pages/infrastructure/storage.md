# Storage pools

## Purpose

Storage pools and their volumes: create, clone and resize.

## How to get there

- Route: `/storage`
- Search: press ⌘K (Ctrl+K) and type **Storage Pools**

## What you can do

- Switch tabs or filter: Pool → volumes.
- Create volume.
- Clone.
- Resize.
- Refresh.

**If it is empty:** No storage pools / No volumes.

**It worked when:** Volume listed.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Storage (Storage)](../platform/platform-storage.md)
- [Disk Images](disk-images.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
