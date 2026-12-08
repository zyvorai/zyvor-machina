# Virtual Machines

## Purpose

Fleet VM finder across enrolled hosts.

## How to get there

- Route: `/platform/vms`
- Search: press ⌘K (Ctrl+K) and type **Virtual Machines**

## What you can do

- Switch tabs or filter: Lenses: Grid/Gallery/Table/Topology/Timeline/Heatmap/Migration; Smart Folders; tags.
- New VM.
- Open Cinema.
- SSH.
- Power.
- Delete.
- Prune missing.

**If it is empty:** No machines → create VM / change folder.

**It worked when:** VM in folder; power state updates.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Overview](platform.md)
- [Hosts](platform-hosts.md)
- [Create VM from ISO](platform-create-iso.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Page index](../../PAGE_INDEX.md)
