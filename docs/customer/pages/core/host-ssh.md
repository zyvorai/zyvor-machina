# SSH — hypervisor

## Purpose

A browser SSH session on the hypervisor itself.

## How to get there

- Route: `/host-ssh`
- Search: press ⌘K (Ctrl+K) and type **Host SSH**

## What you can do

- Switch tabs or filter: Quick user cards.
- Pick user (root/admin).
- Connect SSH console.

**If it is empty:** Hostname undetermined → back to Dashboard.

**It worked when:** Shell session connected.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Dashboard](home.md)
- [Host overview](../monitoring/node.md)
- [Getting Started](../../getting-started.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
