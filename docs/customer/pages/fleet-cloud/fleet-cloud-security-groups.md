# Security Groups

## Purpose

Firewall rules that you attach to instances.

## How to get there

- Route: `/fleet-cloud/security-groups`
- Search: press ⌘K (Ctrl+K) and type **Security Groups**

## What you can do

- Create group.
- Add rules.
- Delete.

**If it is empty:** No security groups.

**It worked when:** Rules applied; attachable.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Fleet Cloud Instances](fleet-cloud-instances.md)
- [Create Fleet Cloud instance](fleet-cloud-create.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
