# Datacenter

## Purpose

The hosts the controller manages, in one inventory.

## How to get there

- Route: `/platform/datacenter`
- Search: press ⌘K (Ctrl+K) and type **Datacenter View**

## What you can do

- Switch tabs or filter: Multi-hypervisor scope.
- Refresh inventory.

**If it is empty:** Empty inventory → enroll hosts.

**It worked when:** Hosts listed with honest scope.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Hosts](platform-hosts.md)
- [Topology](platform-topology.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
