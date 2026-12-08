# Game days

## Purpose

Game days inject faults into your own VMs under a lease: network latency and loss, partitions, slow disks and crashes. Health probes abort the run and lift every fault when the service suffers, and each step gets a report.

## How to get there

- Route: `/fleet-cloud/chaos`
- Search: press ⌘K (Ctrl+K) and type **Game days**

## What you can do

- Define an experiment: the target VMs, the faults, their duration and the health probes that must stay green.
- Start a run; faults are leased and lifted automatically when the lease ends or a probe fails.
- Read the per-step report of what was injected and how the service responded.
- Only run game days on VMs you are allowed to disturb; the faults are real.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
