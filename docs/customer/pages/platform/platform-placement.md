# Placement & HA

## Purpose

Placement suggestions, migrations, fencing and high availability events.

## How to get there

- Route: `/platform/placement`
- Search: press ⌘K (Ctrl+K) and type **Disaster Recovery**

## What you can do

- Switch tabs or filter: Recs / migrations / fence / HA events.
- Toggle DRS auto-migrate.
- Refresh.
- Migrate (precheck).

**If it is empty:** Cluster load balanced (no recs).

**It worked when:** Migration job recorded.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [HA Events](platform-ha.md)
- [Migration Radar](platform-migration.md)
- [Virtual Machines](platform-vms.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
