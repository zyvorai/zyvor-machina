# Applications

## Purpose

Group VMs that form one application, then start, stop or back them up together.

## How to get there

- Route: `/platform/applications`
- Search: press ⌘K (Ctrl+K) and type **Applications**

## What you can do

- Switch tabs or filter: App Launchpad icons.
- New Application.
- Start all.
- Stop all.
- Backup all VMs.

**If it is empty:** No application groups → Create Application (need VMs).

**It worked when:** Group starts/stops as stack.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Virtual Machines](platform-vms.md)
- [Time Machine](platform-backups.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
