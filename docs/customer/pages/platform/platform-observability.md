# Observability

## Purpose

Service level objectives and API traces.

## How to get there

- Route: `/platform/observability`
- Search: press ⌘K (Ctrl+K) and type **Observability**

## What you can do

- Switch tabs or filter: SLO / traces panels.
- Refresh.

**If it is empty:** No SLO policies / No API traces.

**It worked when:** Metrics & traces present.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Monitoring](platform-activity.md)
- [Live Metrics](../monitoring/events.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
