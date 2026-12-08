# Dashboard

## Purpose

Host dashboard — VM inventory pulse, Vessel container shortcuts when Podman/Docker is connected, and quick links.

## How to get there

- Route: `/`
- Search: press ⌘K (Ctrl+K) and type **Dashboard**

## Notes

- If control-plane proxy URL is set, `/` may redirect to `/platform` (Overview).

## What you can do

- Switch tabs or filter: Guest strip; K8s status card.
- Refresh.
- Create VM.
- Create container.
- Reboot/Shutdown host.
- Open Platform.
- Run system check.

**If it is empty:** Stats show 0 guests — use Create VM.

**It worked when:** Guests count + running badge update; metrics populate.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Virtual Machines](vms.md)
- [Create new guest VM](create.md)
- [Overview](../platform/platform.md)
- [System Check](../monitoring/system-check.md)
- [Containers](../infrastructure/containers.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](home.md)
- [Page index](../../PAGE_INDEX.md)
