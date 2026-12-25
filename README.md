<div align="center">

<img src="social/og.png" width="840" alt="Machina: your metal, your cloud. The overview page with sample data." />

# Machina

### A private cloud on your own Linux and KVM hosts

**[Website](https://zyvorai.github.io/zyvor-machina/)** &nbsp;·&nbsp; [Install](docs/install.md) &nbsp;·&nbsp; [Tutorial](docs/tutorial.md) &nbsp;·&nbsp; [Configuration](docs/reference/configuration.md) &nbsp;·&nbsp; [API](docs/api.md)

[![CI](https://github.com/zyvorai/zyvor-machina/actions/workflows/ci.yml/badge.svg)](https://github.com/zyvorai/zyvor-machina/actions/workflows/ci.yml)
[![License: Zyvor Production v2.0](https://img.shields.io/badge/License-Zyvor%20Production%20v2.0-orange.svg)](LICENSE)

</div>

Machina runs virtual machines on one Linux host or a fleet of them, from a web console, a REST API and a command line.
It is a few Rust services on plain Linux, libvirt and KVM, with an embedded database, so one person can install,
understand and upgrade it.

- **Virtual machines:** create, clone, snapshot, back up and migrate, with VNC, SPICE, serial and SSH consoles in the browser.
- **A fleet:** a controller and an agent per host, with high availability, scheduling and live migration.
- **Fleet Cloud:** instances, volumes, networks, security groups, load balancers and an EC2-compatible API served by the controller.
- **Networking and security:** an eBPF datapath (`machina-bpfd`) and VM network policy.
- **AI assistant:** proposes operational changes and waits for approval before making them.

![The overview page: one card per host](assets/ux/machina-dashboard-dark.png)

## Install

On a Linux host with KVM, systemd and `git`, as your own user (who can use `sudo`):

```bash
git clone https://github.com/zyvorai/zyvor-machina.git machina && cd machina && ./machinactl deploy
```

`deploy` installs the dependencies, builds (including the web UI), installs the daemon, starts it and verifies it. The first
build takes a while. Then open `https://<host>:5092` and sign in with a Linux account on that host (PAM). Create one with
`sudo useradd -m alice && sudo passwd alice` if you need to.

A release tarball, packages, a remote deploy and a fleet are covered in [docs/install.md](docs/install.md).

## Your first VM

1. Open **Create VM** in the console, choose a name, size and install ISO, and create it.
2. Open the VM from **Virtual Machines**, press **Start**, then open its console.

![Create a VM](assets/ux/machina-create-dark.png)

Steps, the REST equivalent, adding hosts to a fleet and backups are in [docs/tutorial.md](docs/tutorial.md).

## Components

| Component | Port | Role |
|---|---|---|
| `machina-daemon` | `5092` | Single-host API, sign-in and roles, console proxies, web UI |
| `machina-controller` | `5093` | Fleet, HA, scheduling, Fleet Cloud, AI (SQLite or PostgreSQL) |
| `machina-agent` | `50051`, `50052` | Per-host gRPC agent and its console proxy |
| `machina-bpfd` | unix socket | Root eBPF datapath and telemetry |

The daemon alone is a complete single-host manager. Add the controller and an agent per host for a fleet.

## Documentation

| | |
|---|---|
| [docs/install.md](docs/install.md) | Install, sign in, join nodes, upgrade, back up the controller |
| [docs/tutorial.md](docs/tutorial.md) | First VM, console, fleet, backups |
| [docs/reference/configuration.md](docs/reference/configuration.md) | Every `config.toml` setting and the environment files |
| [docs/api.md](docs/api.md) | REST API and the generated OpenAPI documents |
| [CHANGELOG.md](CHANGELOG.md) | What changed in each release |
| [CLAUDE.md](CLAUDE.md) | Architecture and code conventions |

`./machinactl help` lists every command.

## Develop

The Rust workspace needs Linux libvirt headers, so build on Linux (or use `./scripts/deploy-remote.sh user@host --remote-build`
from a Mac). The web UI builds anywhere.

```bash
make build && make test && make lint       # Rust workspace (Linux)
cd web && npm install && npm run dev       # UI on :3000, proxied to a daemon on :5092
cd web && npm test && npm run build        # vitest, typecheck, bundle
```

See [CONTRIBUTING.md](CONTRIBUTING.md). Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

## Releases

Server releases are on the [releases page](https://github.com/zyvorai/zyvor-machina/releases) with a tarball per
architecture, checksums and an SBOM. Machina for Mac is a separate native client for a daemon or controller you run
elsewhere, released as `macos-v*` ([latest](https://github.com/zyvorai/zyvor-machina/releases/tag/macos-v0.5.0)).

## License

**Free, with no order** ([Machina Free Use Addendum](FREE-USE-ADDENDUM.md)): evaluate on any number of nodes for 60 days (no production use), or run up to 3 nodes, production included. This applies where other text here says a paid order is needed.

Machina is source-available under the [Zyvor Production Licence v2.0](LICENSE) (SPDX `LicenseRef-Zyvor-Production-2.0`).
A 30-day trial is available on request from sales@zyvor.dev; production use needs a paid subscription. Plans and terms are in
[legal/LICENSING-MODEL.md](legal/LICENSING-MODEL.md). Contributions are accepted under the same license.
