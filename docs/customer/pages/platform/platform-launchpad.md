# Launchpad (on Overview)

## Purpose

Launchpad tiles live on Overview (`/platform`) — there is no separate `/platform/launchpad` route.

## How to get there

- Route: `/platform/launchpad`
- Search: press ⌘K (Ctrl+K) and type **Launchpad (Overview)**

## Notes

- There is **no** standalone `/platform/launchpad` route — Launchpad tiles are embedded on Overview.

## What you can do

- Switch tabs or filter: Operations launchpad on Overview.
- Open /platform.
- Use Operations launchpad tiles (Create VM, Security, Finder, Recovery, GPU, Migration, Templates, Cinema, Live Wall).

**If it is empty:** There is no separate /platform/launchpad route.

**It worked when:** Tile opens the target surface.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Overview](platform.md)
- [Blueprints](platform-blueprints.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Page index](../../PAGE_INDEX.md)
