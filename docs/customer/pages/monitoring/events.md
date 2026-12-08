# Live Metrics

## Purpose

Live per-VM metrics charts.

## How to get there

- Route: `/events`
- Search: press ⌘K (Ctrl+K) and type **Live Metrics**

## What you can do

- Switch tabs or filter: Per-VM metrics.
- Refresh.

**If it is empty:** No running VMs with metrics.

**It worked when:** Charts update for running guests.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Host overview](node.md)
- [Virtual Machines](../core/vms.md)
- [Monitoring](../platform/platform-activity.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
