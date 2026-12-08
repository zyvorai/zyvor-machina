# Kubernetes

## Purpose

The state of the cluster and its nodes.

## How to get there

- Route: `/k8s`
- Search: press ⌘K (Ctrl+K) and type **Kubernetes**

## What you can do

- Switch tabs or filter: Cluster/node status.
- Refresh contexts.
- Open workloads.
- Open Security Center.

**If it is empty:** No cluster nodes.

**It worked when:** Nodes Ready.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Kubernetes Workloads](k8s-workloads.md)
- [Kata + Cloud Hypervisor](k8s-kata.md)
- [Security Center](../platform-security/platform-zeus-security.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
