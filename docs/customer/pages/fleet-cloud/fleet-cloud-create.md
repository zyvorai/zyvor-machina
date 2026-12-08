# Create Fleet Cloud instance

## Purpose

Launch an instance from an image, a flavor, a network, a key pair and security groups.

## How to get there

- Route: `/fleet-cloud/create`
- Search: press ⌘K (Ctrl+K) and type **Create Instance**

## What you can do

- Switch tabs or filter: Wizard fields.
- Pick image/flavor/network/keypair/SGs.
- Create instance.

**If it is empty:** No flavors → create flavor first.

**It worked when:** Instance listed running.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Images](fleet-cloud-images.md)
- [Flavors](fleet-cloud-flavors.md)
- [Fleet Cloud Instances](fleet-cloud-instances.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
