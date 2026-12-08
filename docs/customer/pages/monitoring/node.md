# Host overview

## Purpose

This host's CPU, memory and disk use, with history, processes and package upgrades.

## How to get there

- Route: `/node`
- Search: press ⌘K (Ctrl+K) and type **Host Overview**

## What you can do

- Switch tabs or filter: Resource gauges; history charts.
- Refresh.
- Install/start libvirt.
- Kill process.
- Package upgrade links.

**If it is empty:** Could not load host info.

**It worked when:** CPU/mem/disk gauges live.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Live Metrics](events.md)
- [Systemd Services](../core/services.md)
- [System Logs](logs.md)
- [Host Networking](../infrastructure/host-networking.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
