# Fleet

## Purpose

Other Machina hosts added as peers: their VMs in one list, and placement suggestions for new ones.

## How to get there

- Route: `/fleet`
- Search: press ⌘K (Ctrl+K) and type **Fleet**

## What you can do

- Switch tabs or filter: Peer list; placement vCPU/mem.
- Refresh.
- Create on best peer.
- Start/Shutdown/Stop peer VMs.
- Placement suggest.

**If it is empty:** No fleet peers → add peers in Settings.

**It worked when:** Peers online; VMs aggregated.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Virtual Machines](vms.md)
- [Hosts](../platform/platform-hosts.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
