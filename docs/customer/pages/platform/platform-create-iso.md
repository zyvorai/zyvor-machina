# Create VM from ISO

## Purpose

Create a VM that installs from an approved ISO.

## How to get there

- Route: `/platform/create-iso`
- Search: press ⌘K (Ctrl+K) and type **Create ISO**

## What you can do

- Switch tabs or filter: Network: Default DHCP.
- Create.
- Import .pub.
- Open Content Library.

**If it is empty:** No approved ISOs → Content Library.

**It worked when:** VM task queued; appears in Finder.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Content Library](platform-content.md)
- [Virtual Machines](platform-vms.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
