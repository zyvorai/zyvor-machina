# Kubernetes Clusters

## Purpose

Kubernetes Clusters — create, scale, upgrade and delete k3s clusters across enrolled hosts (opt-in on the controller and each host). Page at `/platform/k8s-clusters`.

## How to get there

- Route: `/platform/k8s-clusters`
- Search: press ⌘K (Ctrl+K) and type **Kubernetes Clusters**

## What you can do

- Drill into a VM, host, or Fleet Cloud resource for consoles and detail panels.
- For mutating actions (create/delete VM, apply firewall, Fleet Cloud change): confirm the target host and role (Admin/Operator).

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
