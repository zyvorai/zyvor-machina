# Floating IPs

## Purpose

Make a port on an instance reachable from outside, using port forwards.

## How to get there

- Route: `/fleet-cloud/floating-ips`
- Search: press ⌘K (Ctrl+K) and type **Floating IPs**

## What you can do

- Switch tabs or filter: Instance forwards.
- Add forward.
- Refresh.

**If it is empty:** No native FIP pool — use port forward.

**It worked when:** Forward works to guest.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Fleet Cloud Instances](fleet-cloud-instances.md)
- [Networking](fleet-cloud-networking.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
