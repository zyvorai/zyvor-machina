# GPUs

## Purpose

The GPUs in the fleet and which host has them.

## How to get there

- Route: `/platform/gpu`
- Search: press ⌘K (Ctrl+K) and type **GPUs**

## What you can do

- Browse hosts.
- Create VM here.
- Open Zyra.

**If it is empty:** No GPU inventory → tag hosts.

**It worked when:** GPUs discovered.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Hosts](platform-hosts.md)
- [Virtual Machines](platform-vms.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
