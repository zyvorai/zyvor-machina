# Platform events

## Purpose

Audit entries, events and tasks from the controller, in one filterable list.

## How to get there

- Route: `/platform/events`
- Search: press ⌘K (Ctrl+K) and type **Event Log**

## What you can do

- Switch tabs or filter: All / Audit / Events / Tasks.
- Apply filters.
- Refresh.

**If it is empty:** No platform events.

**It worked when:** Filtered rows appear.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Audit Log](../monitoring/audit.md)
- [Tasks](platform-tasks.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
