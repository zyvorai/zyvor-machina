# Load Balancers

## Purpose

Spread traffic across several instances.

## How to get there

- Route: `/fleet-cloud/load-balancers`
- Search: press ⌘K (Ctrl+K) and type **Load Balancers**

## What you can do

- Create.
- Add members.

**If it is empty:** No load balancers.

**It worked when:** LB listening with members.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Fleet Cloud Instances](fleet-cloud-instances.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
