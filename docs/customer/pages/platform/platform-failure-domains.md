# Failure Domains

## Purpose

Failure Domains — racks defined by host site and rack labels, and whether HA could re-home each rack if it were lost. Page at `/platform/failure-domains`.

## How to get there

- Route: `/platform/failure-domains`
- Search: press ⌘K (Ctrl+K) and type **Failure Domains**

## What you can do

- Drill into a VM, host, or Fleet Cloud resource for consoles and detail panels.
- For mutating actions (create/delete VM, apply firewall, Fleet Cloud change): confirm the target host and role (Admin/Operator).

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
