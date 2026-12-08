# Monitoring

## Purpose

Live CPU, memory and pressure for VMs and hosts.

## How to get there

- Route: `/platform/activity`
- Search: press ⌘K (Ctrl+K) and type **Monitoring**

## What you can do

- Switch tabs or filter: VMs / Hosts.
- Refresh.
- Switch scope.

**If it is empty:** No running VMs / No hosts.

**It worked when:** Live CPU/mem/PSI.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Virtual Machines](platform-vms.md)
- [Hosts](platform-hosts.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
