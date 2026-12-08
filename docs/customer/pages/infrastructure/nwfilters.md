# Network Filters

## Purpose

libvirt network filters, which restrict the traffic a VM may send and receive.

## How to get there

- Route: `/nwfilters`
- Search: press ⌘K (Ctrl+K) and type **Network Filters**

## What you can do

- Create Filter.

**If it is empty:** No network filters.

**It worked when:** Filter defined.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Networks](networks.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
