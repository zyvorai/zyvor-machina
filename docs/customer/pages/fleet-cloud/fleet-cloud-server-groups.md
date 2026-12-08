# Server Groups

## Purpose

Keep related instances together, or apart on different hosts.

## How to get there

- Route: `/fleet-cloud/server-groups`
- Search: press ⌘K (Ctrl+K) and type **Server Groups**

## What you can do

- Add to group.
- Delete.
- Refresh.

**If it is empty:** No anti-affinity groups yet.

**It worked when:** Group has members.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Fleet Cloud Instances](fleet-cloud-instances.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
