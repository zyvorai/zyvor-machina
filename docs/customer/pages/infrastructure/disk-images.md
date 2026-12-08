# Disk Images

## Purpose

The disk images found on this host, ready to create or import a VM from.

## How to get there

- Route: `/disk-images`
- Search: press ⌘K (Ctrl+K) and type **Disk Images**

## What you can do

- Create VM.
- Import VM.
- Open Jobs.

**If it is empty:** No disk images found.

**It worked when:** Image path usable in create/import.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Create new guest VM](../core/create.md)
- [Import guest VM](../core/import.md)
- [Daemon Jobs](../monitoring/jobs.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
