# SSH keypairs

## Purpose

SSH public keys that can be placed on new instances.

## How to get there

- Route: `/fleet-cloud/keypairs`
- Search: press ⌘K (Ctrl+K) and type **Keypairs**

## What you can do

- Import.
- Delete.
- Refresh.

**If it is empty:** Import-only (no generate).

**It worked when:** Keypair listed.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Create Fleet Cloud instance](fleet-cloud-create.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
