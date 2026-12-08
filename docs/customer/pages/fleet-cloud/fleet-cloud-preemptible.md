# Preemptible

## Purpose

Preemptible instances are VMs that can wait. When a host runs short of memory, the lowest-priority preemptible VMs are saved to disk instead of stopped, and they come back by themselves, lowest priority first, when there is room again.

## How to get there

- Route: `/fleet-cloud/preemptible`
- Search: press ⌘K (Ctrl+K) and type **Preemptible**

## What you can do

- See which VMs are marked preemptible and their priority, and which are currently saved.
- Turn preemption on or off for the platform and mark or unmark a VM.
- Watch the events that explain why a VM was saved or resumed.
- See [Fleet Cloud features](../../../fleet-cloud-features.md) for how pressure is detected and what is guaranteed.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
