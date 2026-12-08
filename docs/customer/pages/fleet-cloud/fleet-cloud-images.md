# Images

## Purpose

The images instances can boot from.

## How to get there

- Route: `/fleet-cloud/images`
- Search: press ⌘K (Ctrl+K) and type **Images**

## What you can do

- Register image.
- Delete.
- Refresh.

**If it is empty:** Empty catalog → register.

**It worked when:** Image ACTIVE for boot.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Create Fleet Cloud instance](fleet-cloud-create.md)
- [Import guest VM](../core/import.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
