# Topology

## Purpose

A graph of hosts and networks.

## How to get there

- Route: `/platform/topology`
- Search: press ⌘K (Ctrl+K) and type **Topology**

## What you can do

- Enroll host.
- Import networks.

**If it is empty:** Enroll hosts and import networks.

**It worked when:** Twin graph populated.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Datacenter](platform-datacenter.md)
- [Networks](platform-networks.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
