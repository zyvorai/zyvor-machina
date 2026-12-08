# vGPU Partitions

## Purpose

vGPU Partitions — split a GPU into mediated-device partitions, give each to a VM, and see which VMs are pinned to a host by one. Page at `/platform/vgpu`.

## How to get there

- Route: `/platform/vgpu`
- Search: press ⌘K (Ctrl+K) and type **vGPU Partitions**

## What you can do

- Drill into a VM, host, or Fleet Cloud resource for consoles and detail panels.
- For mutating actions (create/delete VM, apply firewall, Fleet Cloud change): confirm the target host and role (Admin/Operator).

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
