# Flavors

## Purpose

The instance sizes (vCPUs, memory, disk) people can choose from.

## How to get there

- Route: `/fleet-cloud/flavors`
- Search: press ⌘K (Ctrl+K) and type **Flavors**

## What you can do

- Create flavor.
- Delete.
- Open.

**If it is empty:** No flavors from Compute.

**It worked when:** Flavor selectable in create.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Create Fleet Cloud instance](fleet-cloud-create.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
