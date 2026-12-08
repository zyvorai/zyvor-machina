# Using the Dashboard

## Two kinds of page

| | What it covers | Needs |
|---|---|---|
| **Platform pages** (`/platform/…`) | The whole fleet: VMs, hosts, storage, networks, backups, security, Zyra | The controller |
| **Host pages** (`/vms`, `/storage`, `/networks`, …) | Only the host you are signed in to | Just the daemon |

When the controller is running, the menus lead to the platform pages. The host pages are still there by address and
through search.

## Top bar

| Item | Use it to |
|---|---|
| Menus | Move between Virtual Machines, Workloads, Infra, Ops, Secure, Admin and More |
| Live | See that the page is receiving updates |
| Search (`⌘K`) | Jump to a page, a VM or an action |
| Control Center | Quick status and switches |
| New VM | Start creating a VM |

A warning badge appears next to **Live** when tasks have failed. Click it to see them.

## Looking and changing

Lists and detail pages are safe to explore. Creating, deleting, powering off and firewall changes need the Operator or
Admin role. Long jobs run as tasks; follow them under **Ops** → Tasks.

Consoles (VNC, SPICE, serial, SSH and RDP, depending on the VM) open from the VM's page.

## Related

- [Getting Started](getting-started.md)
- [Page-by-page guides](pages/README.md)
