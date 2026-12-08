# Create new guest VM

## Purpose

Create a new libvirt VM.

## How to get there

- Route: `/create`
- Search: press ⌘K (Ctrl+K) and type **Create VM**

## What you can do

- Switch tabs or filter: Modes: install vs golden; Source & OS → Disk → Network → Cloud-init → Review.
- Install from media or Clone golden image.
- Browse ISO.
- Create VM.
- Save defaults.

**If it is empty:** Need pool/volume or new disk.

**It worked when:** Job/console opens; guest listed on /vms.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Virtual Machines](vms.md)
- [Disk Images](../infrastructure/disk-images.md)
- [Storage pools](../infrastructure/storage.md)
- [Create VM from ISO](../platform/platform-create-iso.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
