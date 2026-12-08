# Sprites

## Purpose

Instant, disposable sandbox VMs — boot on libvirt/QEMU, Cloud Hypervisor, or Firecracker, TTL-reaped automatically, no persistent state.

## How to get there

- Route: `/sprites`
- Search: press ⌘K (Ctrl+K) and type **Sprites**

## What you can do

- New Sprite.
- Refresh.
- Delete.

**If it is empty:** No sprites running → New Sprite.

**It worked when:** Sprite running with TTL.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Virtual Machines](vms.md)
- [Create new guest VM](create.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
