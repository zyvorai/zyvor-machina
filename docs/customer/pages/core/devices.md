# Node Devices

## Purpose

The PCI and USB devices on this host, for example before passing one through to a VM.

## How to get there

- Route: `/devices`
- Search: press ⌘K (Ctrl+K) and type **Node Devices**

## What you can do

- Refresh.

**If it is empty:** No devices found.

**It worked when:** PCI/USB tree visible.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Host overview](../monitoring/node.md)
- [Capabilities](capabilities.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
