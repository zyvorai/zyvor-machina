# Autopilot

## Purpose

Autopilot is capacity management for Fleet Cloud: instance groups scale ahead of the daily or weekly rush, drain from their load balancer, and sleep instead of stopping; VMs are right-sized from their own history and hosts can be consolidated.

## How to get there

- Route: `/fleet-cloud/autopilot`
- Search: press ⌘K (Ctrl+K) and type **Autopilot**

## What you can do

- Review the forecast-based scaling the autopilot proposes for each instance group.
- Review right-sizing and host-consolidation recommendations, each with its evidence.
- Approve a recommendation, or undo one that was applied.
- See [Fleet Cloud features](../../../fleet-cloud-features.md) for what runs automatically and what always waits for approval.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
