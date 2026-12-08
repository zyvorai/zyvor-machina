# Maintenance

## Purpose

Plan maintenance windows and apply host upgrades.

## How to get there

- Route: `/platform/maintenance`
- Search: press ⌘K (Ctrl+K) and type **Maintenance**

## What you can do

- Schedule window.
- Apply upgrades.
- Enroll host.

**If it is empty:** No hosts / No windows.

**It worked when:** Window scheduled.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Upgrade Guide](platform-upgrade.md)
- [Host Enrollment](platform-enroll.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
