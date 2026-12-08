# VM Rightsizing

## Purpose

VMs that look too large or too small, with a resize you can queue.

## How to get there

- Route: `/platform/zyra/rightsizing`
- Search: press ⌘K (Ctrl+K) and type **Rightsizing**

## Notes

- Formerly documented under `/platform/zeus*` (except Security Center, which remains `/platform/zeus/security`).

## What you can do

- Queue single resize.

**It worked when:** Resize task queued.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Recommendations](../platform/platform-recommendations.md)
- [Virtual Machines](../platform/platform-vms.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
