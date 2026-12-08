# Host Networking

## Purpose

The host's bridges, routes, DNS and firewall rules.

## How to get there

- Route: `/host-networking`
- Search: press ⌘K (Ctrl+K) and type **Host Networking**

## What you can do

- Switch tabs or filter: Bridges/routes/DNS/firewall.
- Create Bridge.
- Add Rule.
- Refresh diagnostics.

**It worked when:** Bridge/rule applied.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Networks](networks.md)
- [Host overview](../monitoring/node.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
