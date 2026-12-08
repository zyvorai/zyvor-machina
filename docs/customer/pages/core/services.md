# Systemd Services

## Purpose

Start, stop and enable systemd services on the host, and read their logs.

## How to get there

- Route: `/services`
- Search: press ⌘K (Ctrl+K) and type **Services**

## What you can do

- Start/Stop/Enable units.
- View journal.

**It worked when:** Unit Active.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Host overview](../monitoring/node.md)
- [System Logs](../monitoring/logs.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
