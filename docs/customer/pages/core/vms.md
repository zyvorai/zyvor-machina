# Virtual Machines

## Purpose

Virtual machine inventory for this libvirt host.

## How to get there

- Route: `/vms`
- Search: press ⌘K (Ctrl+K) and type **Virtual Machines**

## What you can do

- Switch tabs or filter: Search; tag filter; Table/Grid; pin.
- Create VM.
- Import VM.
- Start/Stop/Pause/Resume.
- Console/SSH.
- Bulk delete.
- Export JSON/CSV.

**If it is empty:** No guests → Create VM / Import.

**It worked when:** VM appears running; console opens.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Create new guest VM](create.md)
- [Import guest VM](import.md)
- [VM detail: Guest policy](vm-guest-policy.md)
- [Virtual Machines](../platform/platform-vms.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
