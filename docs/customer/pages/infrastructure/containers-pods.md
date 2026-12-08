# Container Pods

## Purpose

Podman pods via Vessel — create and manage shared-namespace container groups (not Kubernetes pods).

## How to get there

- Route: `/containers/pods`
- Search: press ⌘K (Ctrl+K) and type **Container Pods**

## What you can do

- Create pod.
- Start/Stop.
- Refresh.

**If it is empty:** No pods.

**It worked when:** Pod running.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Containers](containers.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
