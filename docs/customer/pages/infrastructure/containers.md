# Containers

## Purpose

Local Podman/Docker containers via Vessel — list, create, lifecycle, and live stats on this host.

## How to get there

- Route: `/containers`
- Search: press ⌘K (Ctrl+K) and type **Containers**

## What you can do

- Create container.
- Start/Stop.
- Refresh.

**If it is empty:** No containers (Vessel/Podman/Docker).

**It worked when:** Container running.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Container Pods](containers-pods.md)
- [Dashboard](../core/home.md)
- [Getting Started](../../getting-started.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
