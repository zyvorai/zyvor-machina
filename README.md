<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/social/machina-banner-dark.png">
  <img src="docs/social/machina-banner-light.png" width="840" alt="Machina: A private cloud on Linux and KVM. Web console, REST API and command line.">
</picture>

[![CI](https://github.com/zyvorai/zyvor-machina/actions/workflows/ci.yml/badge.svg)](https://github.com/zyvorai/zyvor-machina/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/zyvorai/zyvor-machina?label=release&color=0071e3)](https://github.com/zyvorai/zyvor-machina/releases)
[![License: Zyvor Production Licence v2.0](https://img.shields.io/badge/license-Zyvor_Production_Licence_v2.0-0071e3)](LICENSE)

[Quickstart](#quickstart) &nbsp;·&nbsp; [Documentation](docs/README.md) &nbsp;·&nbsp; [Tutorial](docs/tutorial.md) &nbsp;·&nbsp; [Website](https://zyvorai.github.io/zyvor-machina/)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/ux/machina-dashboard-dark.png">
  <img alt="Machina overview page with sample data: one card per host, with CPU, memory and its VMs." src="assets/ux/machina-dashboard.png">
</picture>

Machina runs virtual machines on one Linux host or a fleet of them. It is a few Rust services on plain Linux, libvirt
and KVM, with an embedded database, so one person can install, understand and upgrade it.

<a id="install"></a>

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

| Feature | What it does |
|---|---|
| **Virtual machines** | Create, clone, snapshot, back up and migrate, with VNC, SPICE, serial and SSH consoles in the browser. [Tutorial](docs/tutorial.md) |
| **A fleet** | A controller and an agent per host, with high availability, scheduling and live migration. |
| **Fleet Cloud** | Instances, volumes, networks, security groups, load balancers and an EC2-compatible API served by the controller. |
| **Networking and security** | An eBPF datapath (`machina-bpfd`) and VM network policy. |
| **AI assistant** | Proposes operational changes and waits for approval before making them. |
| **API and CLI** | A REST API with generated OpenAPI documents, and `machinactl`; `./machinactl help` lists every command. [API](docs/api.md) |

<a id="components"></a>

## How it works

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
| **Start** | [Install](docs/install.md) · [Tutorial](docs/tutorial.md) |
| **Reference** | [Configuration](docs/reference/configuration.md) · [REST API](docs/api.md) |
| **Project** | [Develop](docs/develop.md) · [Contributing](CONTRIBUTING.md) · [Architecture and conventions](CLAUDE.md) · [Security policy](SECURITY.md) |
| **Releases** | [Changelog](CHANGELOG.md) · [Releases](https://github.com/zyvorai/zyvor-machina/releases): server tarballs per architecture with checksums and an SBOM, and Machina for Mac (`macos-v*`), a native client for a daemon or controller you run elsewhere |

## License

**Free, with no order** ([Machina Free Use Addendum](FREE-USE-ADDENDUM.md)): evaluate on any number of nodes for 60 days (no production use), or run up to 3 nodes, production included. This applies where other text here says a paid order is needed.

Machina is source-available under the [Zyvor Production Licence v2.0](LICENSE) (SPDX `LicenseRef-Zyvor-Production-2.0`).
A 30-day trial is available on request from sales@zyvor.dev; production use needs a paid subscription beyond the free grants of the [Free Use Addendum](FREE-USE-ADDENDUM.md). Plans and terms are in
[legal/LICENSING-MODEL.md](legal/LICENSING-MODEL.md). Contributions are accepted under the same license.
