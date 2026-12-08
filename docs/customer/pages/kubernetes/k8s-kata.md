# Kata + Cloud Hypervisor

## Purpose

Set up Kata Containers with Cloud Hypervisor so that pods run inside lightweight VMs.

## How to get there

- Route: `/k8s/kata`
- Search: press ⌘K (Ctrl+K) and type **Kata + Cloud Hypervisor**

## What you can do

- Install sequence.
- Apply RuntimeClass.
- Refresh contexts.

**If it is empty:** Need cluster context.

**It worked when:** RuntimeClass present; pod with kata-clh.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Kubernetes](k8s.md)
- [Kubernetes Workloads](k8s-workloads.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
