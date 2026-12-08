# Fleet Cloud Instances

## Purpose

List instances by project, start, stop and reboot them, and open their consoles.

## How to get there

- Route: `/fleet-cloud/instances`
- Search: press ⌘K (Ctrl+K) and type **Instances**

## What you can do

- Switch tabs or filter: Project scope.
- Create instance.
- Start/Stop/Reboot.
- Refresh.
- Console.

**If it is empty:** No instances → Create.

**It worked when:** Instance ACTIVE.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Create Fleet Cloud instance](fleet-cloud-create.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
