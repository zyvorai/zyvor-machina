# Import guest VM

## Purpose

Turn an existing disk image into a VM on this host.

## How to get there

- Route: `/import`
- Search: press ⌘K (Ctrl+K) and type **Import VM**

## What you can do

- Switch tabs or filter: Source path picker.
- Browse disk.
- Import from Fleet Cloud Images.
- Create VM.

**If it is empty:** Need readable disk image.

**It worked when:** Domain defined; appears on /vms.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Virtual Machines](vms.md)
- [Disk Images](../infrastructure/disk-images.md)
- [Images](../fleet-cloud/fleet-cloud-images.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
