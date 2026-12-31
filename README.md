<div align="center">

<img src="docs/assets/hero.svg" width="100%" alt="Machina: A private cloud on Linux and KVM. Web console, REST API and command line.">

[![CI](https://github.com/zyvorai/zyvor-machina/actions/workflows/ci.yml/badge.svg)](https://github.com/zyvorai/zyvor-machina/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/zyvorai/zyvor-machina?label=release&color=0071e3)](https://github.com/zyvorai/zyvor-machina/releases)
[![License: Zyvor Production Licence v2.0](https://img.shields.io/badge/license-Zyvor_Production_Licence_v2.0-0071e3)](LICENSE)

[Quickstart](#quickstart) &nbsp;·&nbsp; [Documentation](docs/README.md) &nbsp;·&nbsp; [Tutorial](docs/tutorial.md) &nbsp;·&nbsp; [Website](https://zyvorai.github.io/zyvor-machina/)

</div>

**One command to a private cloud on the Linux box you already have.**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/ux/machina-dashboard-dark.png">
  <img alt="Machina overview page with sample data: one card per host, with CPU, memory and its VMs." src="assets/ux/machina-dashboard.png">
</picture>

Machina runs virtual machines on one Linux host or a fleet of them. It is a few Rust services on plain Linux, libvirt
and KVM, with an embedded database, so one person can install, understand and upgrade it.

<a id="install"></a>

> **Mac App Store:** *Machina VM Manager* has been submitted to Apple and is awaiting review, so it is not available there yet. The store edition has its own [privacy policy](https://zyvorai.github.io/zyvor-machina/privacy-mac.html).
>
> **Coming in the next version** of the Mac app (not released; not in the version awaiting review, nor in the 0.5.0 download): a VM status filter with counts, copy IP address or SSH command, recent state changes on a VM's Overview, state counts with pinned and problem VMs in the menu bar (and an optional running count, off by default), confirmation before Shut Down, Reboot, Pause and Force Stop throughout the app, and a new icon.

## Quickstart

On a Linux host with KVM, systemd and `git`, as your own user (who can use `sudo`):

```bash
git clone https://github.com/zyvorai/zyvor-machina.git machina && cd machina && ./machinactl deploy
```

`deploy` installs the dependencies, builds (including the web UI), installs the daemon, starts it and verifies it. The first
build takes a while. Then open `https://<host>:5092` and sign in with a Linux account on that host (PAM). Create one with
`sudo useradd -m alice && sudo passwd alice` if you need to.

In the console, choose **Create VM**, set a name, size and install ISO, then open the VM, press **Start** and open its
console. The [tutorial](docs/tutorial.md) has the REST equivalent. A release tarball, packages, a remote deploy and a
fleet are covered in the [install guide](docs/install.md).

<a id="your-first-vm"></a>

## What you get

<table>
<tr>
<td width="33%" valign="top">

**Virtual machines**

Create, clone, snapshot, back up and migrate, with VNC, SPICE, serial and SSH consoles in the browser. [Tutorial](docs/tutorial.md)

</td>
<td width="33%" valign="top">

**A fleet**

A controller and an agent per host, with high availability, scheduling and live migration.

</td>
<td width="33%" valign="top">

**Fleet Cloud**

Instances, volumes, networks, security groups, load balancers and an EC2-compatible API served by the controller.

</td>
</tr>
<tr>
<td width="33%" valign="top">

**Networking and security**

An eBPF datapath (`machina-bpfd`) and VM network policy.

</td>
<td width="33%" valign="top">

**AI assistant**

Proposes operational changes and waits for approval before making them.

</td>
<td width="33%" valign="top">

**API and CLI**

A REST API with generated OpenAPI documents, and `machinactl`; `./machinactl help` lists every command. [API](docs/api.md)

</td>
</tr>
</table>

<a id="components"></a>

## How it works

```mermaid
flowchart LR
  U([Web console · REST API · machinactl]) --> D[machina-daemon :5092<br/>single host]
  U --> C[machina-controller :5093<br/>fleet, HA, scheduling]
  C -- gRPC --> A[machina-agent<br/>one per host]
  D --> K[libvirt + KVM]
  A --> K
```

| Component | Port | Role |
|---|---|---|
| `machina-daemon` | `5092` | Single-host API, sign-in and roles, console proxies, web UI |
| `machina-controller` | `5093` | Fleet, HA, scheduling, Fleet Cloud, AI (SQLite or PostgreSQL) |
| `machina-agent` | `50051`, `50052` | Per-host gRPC agent and its console proxy |
| `machina-bpfd` | unix socket | Root eBPF datapath and telemetry |

The daemon alone is a complete single-host manager. Add the controller and an agent per host for a fleet.

## Documentation

| Topic | Pages |
|---|---|
| **Start** | [Install](docs/install.md) · [Tutorial](docs/tutorial.md) · [Apps](docs/apps.md) (experimental, not yet tested) |
| **Reference** | [Configuration](docs/reference/configuration.md) · [REST API](docs/api.md) |
| **Project** | [Develop](docs/develop.md) · [Contributing](CONTRIBUTING.md) · [Architecture and conventions](CLAUDE.md) · [Security policy](SECURITY.md) |
| **Releases** | [Changelog](CHANGELOG.md) · [Releases](https://github.com/zyvorai/zyvor-machina/releases): server tarballs per architecture with checksums and an SBOM, and Machina for Mac (`macos-v*`), a native client for a daemon or controller you run elsewhere |

## Licence

**Free** on up to 3 nodes for your own use, production included.\
**Free to evaluate** for 60 days on any number of nodes (not for production).\
**Anything else** needs a paid order: [pricing](https://zyvor.dev/pricing) · sales@zyvor.dev

Source-available under the [Zyvor Production Licence v2.0](LICENSE) with the
[Free Use Addendum](FREE-USE-ADDENDUM.md). Those files are the terms; this is a summary.
Earlier releases keep the licence they shipped with.

A 30-day trial key is available from sales@zyvor.dev.
