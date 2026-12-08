# Network topology

## Purpose

A diagram of the networks and the instances on them.

## How to get there

- Route: `/fleet-cloud/topology`
- Search: press ⌘K (Ctrl+K) and type **Network Topology**

## What you can do

- Inspect graph.

**If it is empty:** Empty until nets/instances.

**It worked when:** Topology shows nets+VMs.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Networking](fleet-cloud-networking.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
