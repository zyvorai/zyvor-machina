# System Logs

## Purpose

The system journal, filtered by service and priority.

## How to get there

- Route: `/logs`
- Search: press ⌘K (Ctrl+K) and type **System Logs**

## What you can do

- Switch tabs or filter: Unit/priority filters.
- Filter.
- Follow journal.

**It worked when:** Log lines stream.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Host overview](node.md)
- [Systemd Services](../core/services.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
