<div align="center">

<img src="social/og.png" width="840" alt="Machina: your metal, your cloud. The overview page with sample data." />

# Machina

### A private cloud on your own Linux and KVM hosts

**[Website](https://zyvorai.github.io/zyvor-machina/)** &nbsp;·&nbsp; [Install](#quickstart) &nbsp;·&nbsp; [Quickstart guide](docs/QUICKSTART.md) &nbsp;·&nbsp; [Mac app, 30-day trial](https://github.com/zyvorai/zyvor-machina/releases/tag/macos-v0.5.0) &nbsp;·&nbsp; [zyvor.dev/buy](https://zyvor.dev/buy)

[Client overview (PDF)](docs/Zyvor-Machina-Client-Overview.pdf)

[![CI](https://github.com/zyvorai/zyvor-machina/actions/workflows/ci.yml/badge.svg)](https://github.com/zyvorai/zyvor-machina/actions/workflows/ci.yml)
[![License: Zyvor Production v2.0](https://img.shields.io/badge/License-Zyvor%20Production%20v2.0-orange.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-daemon%20%C2%B7%20controller%20%C2%B7%20agent%20%C2%B7%20bpfd-000000?logo=rust)](Cargo.toml)
[![KVM](https://img.shields.io/badge/libvirt-QEMU%2FKVM-2997ff)](docs/README.md)
[![Website](https://img.shields.io/badge/Website-zyvorai.github.io%2Fzyvor--machina-0071e3)](https://zyvorai.github.io/zyvor-machina/)

[![Book a demo](https://img.shields.io/badge/Book_a_demo-0071e3?style=for-the-badge)](https://zyvor.dev/schedule?utm_source=github&utm_medium=machina&utm_campaign=readme_hero)
[![30-day PoC](https://img.shields.io/badge/30--day_PoC-000000?style=for-the-badge)](https://zyvor.dev/poc?utm_source=github&utm_medium=machina&utm_campaign=readme_hero)

</div>

Machina runs virtual machines on one Linux host or a fleet of them, from a web console, a REST API and a command line.
It is a handful of Rust services on plain Linux and KVM, with an embedded database, so one person can install,
understand and upgrade it.

**What you get**

- **Virtual machines:** create, clone, snapshot, back up and migrate, with VNC, SPICE, serial and SSH consoles in the browser.
- **A fleet:** high availability with fencing, load balancing across hosts (DRS) and live migration.
- **Self-service cloud:** Fleet Cloud, with instances, volumes, networks, security groups, load balancers and an EC2-compatible API.
- **Networking and security:** its own eBPF datapath, VM network policy and a firewall.
- **AI operations:** Zyra proposes changes and waits for approval before making them.

**Is it for you?** Machina suits the fleets you own: a lab, a branch, a sovereign region or a move off VMware. If you run
thousands of isolated tenants, or need Neutron's OVN/VXLAN/BGP features, choose OpenStack instead.
[Maturity by area](#maturity) says plainly what is stable, preview or not yet proven.

![Deploy Machina on one host with one command](docs/social/anim/deploy-single-host.svg)

---

## Quickstart

A source build on a Linux host with KVM, root and systemd. `./machinactl deploy` installs most system packages itself, but
only on Debian/Ubuntu and Fedora/RHEL-family hosts, and **it does not succeed on a clean host without the steps below**.
Do these first, as the user who will run `deploy`:

1. **Rust (rustup), for that user.** `deploy` installs dependencies as root but builds as your own user; if `cargo` is not
   already on that user's login-shell `PATH`, the build stops with "cargo: not found".
2. **`protoc`** (`sudo apt-get install protobuf-compiler` or `sudo dnf install protobuf-compiler`). `deploy` does not install it.
3. **Node.js 22** (what CI uses) with npm, for the web console. `deploy` only installs the distribution's `nodejs` when none
   is present, and that can be too old for the web build.
4. **The `guestkit` sibling checkout** at the commit CI pins, next to the `machina` directory.

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y && source "$HOME/.cargo/env"
git clone https://github.com/zyvorai/zyvor-guestkit.git guestkit
git -C guestkit checkout c96f87dd1794df41796b9d02a71680ee5fcdbebe
git clone https://github.com/zyvorai/zyvor-machina.git machina && cd machina
./machinactl deploy        # deps · build (incl. web UI) · install · start · verify
# open https://<host>:5092 and sign in with a Linux (PAM) account on that host
```

`deploy` installs the daemon and web console only (no controller, agent or generated `admin`) and puts files under
`/usr/local` and `/etc/machina`; `./machinactl deploy --no-web` skips the web UI. Details:
[build-from-source prerequisites](docs/QUICKSTART.md#build-from-source-single-host).

**Downloads.** The server release, [Machina 0.5.2](https://github.com/zyvorai/zyvor-machina/releases/tag/v0.5.2), has one tarball per architecture (`machina-0.5.2-linux-amd64.tar.gz` and `-arm64`) with the daemon, controller, agent, `machina-bpfd`, the web UI, systemd units and an `install.sh`, plus `SHA256SUMS-<arch>` with a Sigstore signature and a CycloneDX SBOM. There are no `.deb`/`.rpm` files. The Mac app is a separate release (`macos-v0.5.0`). You can also build from source (above). The install path (controller, agent, generated `admin`) is in [docs/INSTALL.md](docs/INSTALL.md).

**Signing in.** The web console accepts Linux accounts through PAM only (create one with `sudo useradd -m alice && sudo passwd alice`). The `admin` password that package installs generate (`sudo machinactl show-login`) works only against the controller API on `:5093`, not the console. Details, the roles file and the dev flags: [INSTALL.md, Signing in](docs/INSTALL.md#signing-in-console-and-controller-api). Controller state is embedded SQLite; for PostgreSQL see [Database](#database-sqlite-or-postgresql).

From your laptop to a remote host (sources are rsync'd and built on the server; nothing compiles locally):

```bash
./scripts/deploy-remote.sh user@host                  # build + install daemon and web UI on the server
./scripts/deploy-remote.sh user@host --platform       # plus controller and agent
./scripts/deploy-remote.sh user@host --remote-build   # compile only, no install (fast build check)
```

### Requirements

- 64-bit Linux (x86_64 or aarch64) with VT-x/AMD-V, so `/dev/kvm` exists, and libvirt. Packages are published for both (see Downloads above).
- Ubuntu, Debian, Fedora, RHEL/Alma/Rocky, openSUSE or Arch (`./machinactl deps` handles the Debian and Fedora/RHEL families only; elsewhere install the packages yourself).
- Native eBPF: kernel with BTF and cgroup v2; 6.6+ for TCX attach, BPF-LSM (`lsm=...,bpf`) for VMM guard enforcement, 6.12+ for the sched_ext scheduler. `GET /api/v1/bpf/status` shows what your kernel supports.
- Ports: `5092` (daemon, web UI), `5093` (controller), `50051`/`50052` (agent). [Full port list →](docs/handbook/README.md#ports)
- Any current browser; consoles need no plugins.

| Next step | Where |
|---|---|
| One copy-paste path: controller, node, VM, backup | [Quickstart](docs/QUICKSTART.md) |
| First login and workflows | [Getting started](docs/customer/getting-started.md) |
| Every screen, explained | [Page-by-page guides](docs/customer/pages/README.md) |
| Ports, auth, TLS, config | [Admin configuration](docs/handbook/admin-configuration.md) |
| Production pilot checklist | [Customer site readiness](docs/CUSTOMER_SITE_READINESS.md) |
| Contributor setup | [Engineering onboarding](docs/ENGINEERING_ONBOARDING.md) |
| Everything else | [Docs index](docs/README.md) · [Website](https://zyvorai.github.io/zyvor-machina/) |

---

## Screens

The real web interface, drawn with an invented sample fleet (three hosts, twelve VMs). Regenerate with
`scripts/capture-screens.sh`.

![Overview page: one card per host](docs/ux/machina-dashboard-dark.png)

### Virtual machines

Create, clone, snapshot, back up and migrate. Cloud-init, GPU and PCI passthrough, golden images built with Packer
(Linux, plus Windows 10/11 through dockur when enabled), networks, storage pools and nwfilters.
[VM guide →](docs/customer/pages/core/vms.md)

![Create a VM: guided wizard with a live summary](docs/ux/machina-create-dark.png)

**Consoles need no gateway.** `machina-daemon` proxies noVNC, SPICE, serial and SSH itself, behind the same roles and
audit log as everything else. [Console architecture →](docs/consolehub-architecture.md)

### A fleet

Add hypervisors with a gRPC agent over TLS. The controller keeps the desired state, fails VMs over when a host dies,
balances load and live-migrates between hosts. [Controller HA and DRS →](docs/controller-ha.md)

### Fleet Cloud

Self-service in the style of a public cloud: flavors, images, instances, volumes and snapshots, security groups, key
pairs, floating IPs, server groups, stacks, projects and load balancers, all served by the controller. On top of that
are EC2-style tags and ids, instance types, user data, Elastic IPs and a NAT gateway, instance metadata, alarms with
scaling actions and project-scoped API keys.
[Fleet Cloud →](docs/customer/pages/fleet-cloud/fleet-cloud.md) · [EC2 semantics →](docs/cloud-ec2-semantics.md) ·
[Features OpenStack doesn't have →](docs/fleet-cloud-features.md)

![Fleet Cloud](docs/ux/machina-fleet-cloud-dark.png)

### Zyra AI

Diagnostics across the fleet, incident correlation, rightsizing and plain-language operations. Bring your own LLM
provider (keys are encrypted at rest). Every change goes through an approval queue.
[Zyra AI →](docs/customer/pages/platform-security/platform-zyra.md)

Four read-only tools help you decide before approving: **Change Review**, **Postmortem Writer**, **Fleet Digest** and
**Migration Order Advisor**. Their status is in [claims C67 to C70](docs/claims.md).
[Guide →](website/docs/operations/zyra-ai.md)

![Zyra Assistant](docs/ux/machina-zyra-dark.png)

### Networking and security

One root service, `machina-bpfd`, is Machina's own eBPF datapath. There is no separate Cilium, Tetragon or firewall
agent to run.

| Area | What it does |
|---|---|
| Load balancing | Maglev service load balancing for Kubernetes (socket level, NodePort at TC or XDP, DSR) and QUIC-LB at XDP |
| Kubernetes CNI (opt-in) | `machina-cni` replaces flannel and kube-proxy where you choose it, with NetworkPolicy and Cilium policy migration. It never takes over an existing CNI |
| VM network policy | Which VM may talk to which, written as CiliumNetworkPolicy YAML and enforced on each VM's tap, without Cilium or Envoy |
| Protection | XDP DDoS shield, emergency node isolation, VM isolation and rate limits, a QEMU sandbox and a BPF-LSM guard around the VM process |
| Visibility | Flows, DNS, L7 (HTTP, TLS SNI, gRPC, Redis, PostgreSQL, MySQL, Kafka), JA3/JA4 fingerprints, network-change audit and per-VM runtime histograms |
| Inside guests | Per-container network and security policy through GuestKit, from the VM's **Guest policy** tab |

VM network policy covers L3/L4, DNS names (`toFQDNs`), L7 (HTTP, gRPC, Kafka, TLS SNI, DNS), TLS interception with
header rewrites, CIDR groups and mutual TLS between hosts. It includes policy trace and flow views (`machinactl netpol`,
`machinactl flow`), flow history, quarantine, just-in-time access, lateral-movement alerts, DNS threat feeds,
plain-English policies, project isolation with egress allowlists and IPs, an encrypted WireGuard overlay, guest address
discovery without an agent, and exportable segmentation evidence.

Anything that can drop traffic starts in observe mode. It enforces only under a time-limited lease that the kernel
honours on its own, and nothing is persisted. [Native eBPF →](docs/ebpf/README.md)

![Native eBPF page with the datapath loaded](docs/ux/machina-native-ebpf-dark.png)

![Security Center](docs/ux/machina-security-dark.png)

### Everything else

- **Identity and access**: PAM, OIDC, SAML and [LDAP](docs/ldap-auth.md) sign-in, role-based access, a full audit trail. [Admin guide →](docs/handbook/admin-configuration.md)
- **Containers**: local Podman/Docker containers and Podman pods next to your VMs. [Containers →](docs/customer/pages/infrastructure/containers.md)
- **Kubernetes**: KubeVirt inventory and a documented migration path. [KubeVirt →](docs/kubevirt-migration.md)
- **FluxVM**: QEMU, Cloud Hypervisor, Firecracker and flux-vm VMs next to libvirt, with VNC, data disks, clone/rename, Secure Boot/TPM, snapshots, backups, hot-add, install ISOs, live migration and fleet HA. [FluxVM →](docs/fluxvm.md)
- **Observability**: Prometheus metrics, OTLP export, PSI/cgroup pressure, alerts and webhooks. [Observability →](docs/guides/observability.md)
- **Storage**: Atlas integration puts VM disks on Ceph RBD, NFS or ZFS volumes with snapshot, backup and restore. [Atlas →](docs/atlas-storage.md)
- **Automation**: [Terraform provider](terraform/machina/README.md), [TypeScript SDK](sdk/typescript/README.md), OpenAPI spec, `machinactl`.

---

## How it fits together

![Four Rust services, one private cloud](docs/ux/readme-architecture.jpg)

| Component | Port | Role |
|---|---|---|
| `machina-daemon` | `:5092` | Single-host API, auth/RBAC, console proxies, web UI |
| `machina-controller` | `:5093` | Fleet, HA, DRS, Fleet Cloud, Zyra AI (SQLite or PostgreSQL) |
| `machina-agent` | `:50051`, `:50052` | Per-host gRPC agent (TLS) for libvirt and eBPF ops; `:50052` is its console proxy |
| `machina-bpfd` | unix socket | Root eBPF datapath, telemetry and enforcement (`/api/v1/bpf/*`) |
| `machina-cni` | — | Opt-in Kubernetes CNI plugin and node agent |
| `machina-scx` | — | Optional sched_ext VM scheduler (kernel 6.12+) |

![Deploy a fleet: agents join, the controller fails a VM over](docs/social/anim/deploy-fleet.svg)

The daemon alone is a complete single-host manager. Add the controller and an agent per host for a fleet; `machina-bpfd` runs on every host that should get the eBPF datapath.

---

## Why Machina

| When this happens… | Machina gives you… |
|---|---|
| You want a private cloud, but OpenStack is a six-week project and a full-time team | A few Rust services, embedded SQLite (PostgreSQL when you outgrow it) and a browser UI on `:5092`; `./machinactl deploy` builds and installs the single-host daemon from source once the [prerequisites](#quickstart) are in place |
| VMware renewal quotes keep climbing | Open KVM/libvirt underneath, with HA failover, DRS and live migration on top |
| libvirt ops live in a pile of `virsh` scripts | One dashboard, a REST API with 1,000+ routes, a CLI and a Terraform provider over the same model |
| Every console needs its own gateway | noVNC, SPICE, serial and SSH proxied by the daemon, with RBAC and audit |
| Networking means Cilium + Tetragon + kube-proxy + a firewall agent | One eBPF service, `machina-bpfd`: load balancing, DDoS shield, VM isolation, flow visibility |
| On-call means triaging the same incidents at 3 a.m. | Zyra AI diagnoses, correlates and proposes the fix, then waits for a human approval |

**Evaluating?** [Why Machina](docs/buyers/why-machina.md) (five minutes) · [Alternatives](docs/buyers/machina-vs-alternatives.md) · [Security and compliance](docs/buyers/security-and-compliance.md) · [30-day evaluation plan](docs/buyers/evaluation-guide.md). **Using it?** [Tutorials](docs/tutorials/README.md) (incl. [FluxVM day two](docs/tutorials/07-fluxvm-day-two.md)) · [Cookbook](docs/users/cookbook.md) · [Docs site](https://zyvorai.github.io/zyvor-machina/).

![Capabilities at a glance: Run, Secure, Scale, Operate](docs/ux/readme-capabilities.jpg)

---

## Beyond the basics

### Capacity and cost

| | |
|---|---|
| **Scale to zero** | Idle VMs sleep (memory saved to disk, RAM handed back to the host) and wake on the first packet sent to them. [How →](docs/fleet-cloud-features.md#scale-to-zero) |
| **Time travel** | Fork a running VM in seconds, with or without its RAM; scheduled restore points and one-click rewind. [How →](docs/fleet-cloud-features.md#time-travel) |
| **Stacks you describe** | Say what you want in a sentence; get a template, a dry run (quota, placement, cost, policy replay), an approval, then a stack that heals its own drift. [How →](docs/fleet-cloud-features.md#stacks-you-describe) |
| **Autopilot capacity** | Instance groups scale ahead of the daily or weekly rush, drain from their load balancer, and sleep instead of stopping; VMs are right-sized from their own history and hosts consolidated, each through an approval you can undo. [How →](docs/fleet-cloud-features.md#autopilot-capacity) |
| **Preemptible instances** | VMs that can wait give way when a host runs short of memory: saved to disk instead of stopped, back by themselves, lowest priority first, when there is room. [How →](docs/fleet-cloud-features.md#preemptible-instances) |
| **Quick create and Fix-it** | Image, size, Create; then a one-click Fix-it list (guest agent, backups) in Command Center. |

### Resilience and repair

| | |
|---|---|
| **Game days** | Inject latency, loss, partitions, slow disks and crashes into your own VMs under a lease; health probes abort the run and lift every fault when the service suffers; a report per step. [How →](docs/fleet-cloud-features.md#game-days) |
| **Boot Doctor** | A VM that won't boot gets diagnosed and repaired offline through GuestKit, with a backup taken first. |
| **Zyra verify and undo** | Every AI action is checked afterwards ("did it work?") and can be rolled back in one click. |

### Network control

| | |
|---|---|
| **VM quarantine** | Isolate a suspect VM in the eBPF datapath under a time-boxed lease that lapses on its own. |
| **Just-in-time access** | Open a VM's network for a set time, with two-person approval and automatic expiry. |
| **VM flow history** | Service map, learn and replay of VM traffic, with lateral-movement alerts. |
| **DNS threat feeds** | VM network policy blocks known-bad domains from threat feeds. |
| **Plain-English policies** | Describe a VM network policy in words; Zyvor drafts the YAML, dry-runs it against past traffic and applies it after approval. |
| **Project isolation** | Fleet Cloud projects are isolated from each other by default, with per-project egress allowlists and egress IPs that Machina adds to the host and announces itself. |
| **Encrypted cross-host overlay** | WireGuard between hypervisors; VM traffic keeps its identity across hosts, so isolation holds even on NAT networks. |
| **VPC forwarding and ACLs** | Peering, internet-gateway and blackhole routes and stateless network ACLs enforced on the hosts, with `forwardingActive` reported by the EC2 API. Run on two hosts with real packets; gateway egress and guest-VM ACLs not yet run. [Guide →](docs/cloud-fabric.md) |
| **Segmentation evidence** | Export a sealed (SHA-256) JSON or Markdown report of policies, the reachability matrix and denied traffic for audits. |

### Platform

| | |
|---|---|
| **FluxVM backend** | Second hypervisor next to libvirt: QEMU VNC, data disks, clone/rename, Secure Boot/TPM, snapshots, backups, live migration and fleet HA. [Tutorial →](docs/tutorials/07-fluxvm-day-two.md) · [Guide →](docs/fluxvm.md) · [Site →](https://zyvorai.github.io/zyvor-machina/docs/core-concepts/fluxvm) |
| **PostgreSQL controller** | Run the controller on PostgreSQL for large fleets or several controllers; `machinactl db setup pod --migrate` moves an SQLite site over. [Database →](#database-sqlite-or-postgresql) |
| **Production profile** | Opt-in strict startup preflight, master key from a file, JWT key rollover, bounded audit retention, mandatory eBPF datapath, amd64 and arm64 packages. [Guide →](website/docs/operations/production-hardening.md) |
| **Transiva gateway** | Provider discovery and VM migration preview, submit and batch through `/api/v1/transiva/*`. |

**Bare-metal provisioning.** Discover or import BMCs, commission machines over PXE or BMC virtual media, write a
checksum-verified OS image and let each machine join the fleet on first boot, from `machinactl metal …` or the Bare
Metal page. Verified on VMs and BMC emulators, **not yet on physical servers**:
[guide](docs/baremetal-provisioning.md), [claims C49 to C51](docs/claims.md).

**VPC foundations and elastic compute** are available as a first host-local backend. The
[operator guide](docs/cloud-vpc-elastic-compute.md) covers isolation, deployment, CPU scaling and the routing and
peering limits.

[Tutorials](docs/tutorials/README.md) · [Feature guides](docs/guides/README.md) ·
[What is proven on a real host and what is not](docs/claims.md)

---

## Replace OpenStack

![Replace OpenStack, service by service](docs/ux/readme-replace-openstack.jpg)

![Nine OpenStack services collapse into four Machina services](docs/social/anim/openstack-vs-machina.svg)

Machina covers the private-cloud primitives most OpenStack deployments use: identity, compute, networking, images, volumes,
orchestration, load balancing, a dashboard, HA and alarms. It is **not a full drop-in** of every OpenStack extension: native
clients should prefer Machina's REST API or its [EC2-compatible API](#ec2-compatible-api). A
[Keystone / Nova / Glance / Cinder / Neutron compatibility façade](docs/cloud-openstack-api.md) on the controller also lets
`openstack` CLI and Terraform's `openstack` provider drive the same Fleet Cloud resources. Guests move as disk images or through
the [first-party OpenStack importer](docs/migration/from-openstack.md#moving-a-workload) (Platform → Migration → OpenStack).

| OpenStack | Machina |
|---|---|
| Keystone | PAM, OIDC, SAML, LDAP, RBAC, project-scoped API keys; Keystone v3 shim |
| Nova, Placement | `machina-daemon` and `machina-agent` on libvirt/KVM; the controller schedules, with live migration, HA and DRS; Nova v2.1 shim |
| Neutron | Native eBPF VM edge and network policy, VPC objects, NAT, Elastic IPs, WireGuard overlay; Neutron v2.0 shim |
| Glance | Images and templates, Golden Forge builds; Glance v2 shim |
| Cinder | Volumes with I/O limits and snapshots; Atlas for Ceph, NFS or ZFS; Cinder v3 shim |
| Heat | Stacks with dry run, approval and drift repair |
| Octavia | Native layer-4 balancer on the host, no amphora VM |
| Horizon | The web UI, with browser consoles |
| Masakari, Watcher | HA failover and DRS in the controller |
| Ceilometer, Aodh | Metrics history, alarms with scaling actions, Prometheus and OTLP |
| MariaDB, RabbitMQ | SQLite or PostgreSQL; in-memory task bus, NATS optional |

**Gaps, stated plainly:** hyperscale multi-tenancy (thousands of hard-isolated tenants) and OVN/VXLAN/BGP-as-Neutron remain out
of scope; Machina expands networking on its eBPF + VPC fabric instead. The OpenStack façade covers the smoke set in
[cloud-openstack-api.md](docs/cloud-openstack-api.md), not every microversion or ecosystem project (Trove, Manila, …). Import
from a **real** OpenStack cloud has not been run end to end yet (mock + live API smoke: [claims.md](docs/claims.md) C74–C76).
The full map: [Replacing OpenStack](docs/migration/from-openstack.md).

### Machina vs OpenStack, side by side

![Machina vs OpenStack — same private-cloud primitives, a fraction of the moving parts](docs/ux/readme-vs-openstack.jpg)

| | **Machina** | **OpenStack** (typical IaaS) |
|---|---|---|
| Services to run | **4** Rust services | 9+ services (Keystone, Nova, Neutron, Glance, Cinder, Placement, Horizon, Heat, Octavia) |
| Backing infrastructure | Embedded SQLite or PostgreSQL; optional NATS | MariaDB/Galera, RabbitMQ, Memcached |
| Install | `./machinactl deploy` | Kolla-Ansible / OpenStack-Ansible project |
| Smallest useful footprint | A single KVM host | A multi-node control plane |
| Flavors, images, volumes, SGs, stacks, LBs | Yes, in [Fleet Cloud](docs/customer/pages/fleet-cloud/fleet-cloud.md) | Yes, across six projects |
| OpenStack client tools | [Keystone/Nova/Glance/Cinder/Neutron façade](docs/cloud-openstack-api.md) (smoke set) + native REST / EC2 | Native OpenStack APIs |
| Leave OpenStack | First-party [importer](docs/migration/from-openstack.md#moving-a-workload) + disk import + Transiva | N/A |
| Load balancer data plane | On the host, no amphora VM: iptables rules for Fleet Cloud, eBPF Maglev for Kubernetes services | Amphora VMs (Octavia) |
| Network datapath | Native eBPF, lease-gated enforcement | Neutron agents + OVS/OVN |
| Browser consoles | Built into the daemon | noVNC/SPICE proxy services |
| HA failover and DRS | Built in ([controller HA](docs/controller-ha.md)) | Masakari + Watcher (separate projects) |
| AI operations | Zyra AI, approval-gated | Not included |
| Idle VMs | [Scale to zero](docs/fleet-cloud-features.md#scale-to-zero): sleep when idle, wake on the first packet | Shelve and unshelve by hand |
| Copies and rollback | [Time travel](docs/fleet-cloud-features.md#time-travel): live fork (optionally with RAM), restore points, rewind in place | Snapshot uploads a full image to Glance; rebuild from it |
| Orchestration | [Stacks](docs/fleet-cloud-features.md#stacks-you-describe) drafted from a description, dry-run with cost and policy replay, approved, then kept in sync every minute | Heat: hand-written HOT templates; no drift repair |
| Autoscaling and sizing | [Autopilot](docs/fleet-cloud-features.md#autopilot-capacity): seasonal forecast pre-scaling, load-balancer drain, sleep on scale-in, history-based rightsizing and host consolidation with approval and undo | Senlin/Heat alarms react after the fact; Watcher is a separate service; resizes by hand |
| Resilience testing | [Game days](docs/fleet-cloud-features.md#game-days): leased network, disk and crash faults with health-probe abort and a report | Not included; a separate chaos tool |
| Spare capacity | [Preemptible instances](docs/fleet-cloud-features.md#preemptible-instances): saved to disk under memory pressure by priority and restored automatically | Not included; spot capacity deletes the instance |
| Containers and Kubernetes | Podman, KubeVirt | Zun / Magnum (separate projects) |
| **Choose OpenStack when** | | You run thousands of tenants, need OVN/VXLAN/BGP-as-Neutron, or depend on its ecosystem |

Machina targets the fleets you own: a lab, a branch, a sovereign region, a VMware exit. It deliberately trades OpenStack's hyperscale multi-tenancy for a cloud one person can install, understand and upgrade.

---

## Database: SQLite or PostgreSQL

![SQLite or PostgreSQL: start embedded, grow into a shared database](docs/ux/readme-database.jpg)

The controller keeps its state in one database. Both backends come from one source tree and are chosen when the controller is built.

| | SQLite (default) | PostgreSQL |
|---|---|---|
| Setup | None; one file, created and migrated on first start | `machinactl db setup pod\|package\|external` |
| Fits | 1 or 2 hosts, labs, evaluations | Hundreds of machines |
| Controllers | One | Several on different hosts; one leader, hand-over inside the lease |
| Way back | n/a | `machinactl db setup sqlite` (the SQLite file is never touched) |

![Move the controller from SQLite to PostgreSQL with one command](docs/social/anim/deploy-postgres.svg)

```bash
sudo machinactl db setup pod --migrate     # managed PostgreSQL 16 in Podman, copies your SQLite data
sudo machinactl db status                  # backend, login, size, migrations
sudo machinactl db backup                  # pg_dump, or an online copy on SQLite
# or at install time: scripts/install-platform.sh --database pod|package|external|sqlite
```

Every schema change ships as two migrations, and CI prepares every SQL statement against PostgreSQL. **Status:** the PostgreSQL build passes the controller's whole test suite on PostgreSQL 16, and an isolated PostgreSQL-backed controller was run live (two controllers on one database elect one leader and hand over within the lease; 500 machines list in under a second), and a copy of the lab host's real database loaded with identical row counts. Not done yet: a PostgreSQL controller managing real hosts. Until a site has run on it, SQLite stays the safe default ([claim C24](docs/claims.md), [guide](docs/guides/database.md)).

---

## EC2-compatible API

![EC2-compatible API: stock AWS clients to the controller to your hosts](docs/ux/readme-ec2.jpg)

![Launch instances with the aws CLI against Machina](docs/social/anim/ec2-launch.svg)

The controller answers four AWS query services (EC2, Auto Scaling, ELBv2 and CloudWatch-style alarms) with SigV4-signed requests, so
`aws`, boto3 and Terraform's `aws` provider work with an endpoint override. It is a compatibility layer over Machina's own objects, **not AWS**: 289 actions are
mapped, each one applied, recorded as a stored plan, or refused by name, never silently dropped. The per-action status table is generated from the code.

```bash
# an admin creates an access key through the daemon (the secret is shown once)
curl -sk -c jar -X POST https://HOST:5092/api/v1/auth/login -H 'content-type: application/json' -d '{"username":"USER","password":"PASS"}'
curl -sk -b jar -X POST https://HOST:5092/api/v1/platform/controller/api/v1/ec2/access-keys \
     -H 'content-type: application/json' -d '{"description":"ci"}'

# the EC2 endpoint is plain http on the controller's loopback port 5093; run this on the host, or tunnel:
#   ssh -N -L 15093:127.0.0.1:5093 USER@HOST     (then use http://127.0.0.1:15093)
export AWS_ACCESS_KEY_ID=MCAK… AWS_SECRET_ACCESS_KEY=… AWS_DEFAULT_REGION=machina
EC2=http://127.0.0.1:5093/ec2
aws --endpoint-url $EC2 ec2 run-instances --image-id <ImageId> --count 3
aws --endpoint-url $EC2 ec2 describe-instances
```

```python
import boto3   # same endpoint, same keys (run on the host or through the tunnel)
ec2 = boto3.client("ec2", endpoint_url="http://127.0.0.1:5093/ec2", region_name="machina")
print([i["InstanceId"] for r in ec2.describe_instances()["Reservations"] for i in r["Instances"]])
```

**Status:** implemented and unit-tested; not every action has been exercised with a stock client ([what has been run](docs/cloud-ec2-api.md#what-has-been-run-with-a-real-client)). [API and action table →](docs/cloud-ec2-api.md) · [Clients and Terraform →](docs/cloud-ec2-clients.md) · [Semantics →](docs/cloud-ec2-semantics.md)

---

## Maturity

| Area | Status |
|---|---|
| VMs, storage, networks, consoles, auth, audit | Stable |
| Fleet, HA with fencing, DRS, live migration | Stable |
| Fleet Cloud | Stable |
| eBPF observability | Preview |
| eBPF enforcement | Preview, lease-gated |
| `machina-cni` | Preview, opt-in |
| QUIC-LB, AF_XDP, sched_ext, guest policy | Opt-in |
| Zyra AI | Stable, approval-gated |
| Atlas storage integration | Opt-in (`ATLAS_ENABLED=1`) |
| EC2-compatible API | Implemented and unit-tested; not every action run with a stock client ([claims](docs/claims.md)) |
| PostgreSQL controller | Passes the test suite and isolated live runs; not yet run managing real hosts, so SQLite stays the default (C24) |
| OpenStack façade and importer | Smoke set only; importer not run against a real OpenStack cloud (C74 to C76) |
| Bare-metal provisioning | Verified on VMs and BMC emulators, not on physical servers (C49 to C51) |

---

## Releases

The server's latest release is **[v0.5.2](https://github.com/zyvorai/zyvor-machina/releases/tag/v0.5.2)** (2026-12-12); see [CHANGELOG.md](CHANGELOG.md). The Rust crates are all `0.1.0` (the release version comes from the git tag). The Mac app is its own release (`macos-v0.5.0`).

**v0.5.2 (2026-12-12).** FluxVM machines get a real detail page (runtime controls: freeze, hibernate, kill, start from a snapshot, resource limits; correct hardware, disks and metrics), the in-browser SSH console reaches NATed guests, noVNC/Serial controls are readable, AI usage and cost tracking, and a batch of UI fixes. **v0.5.1 (2026-12-10).** The web console loads about eight times faster (precompressed, cached assets) and bad ids or bodies get the JSON error shape. **v0.5.0 (2026-12-10).** Bad YAML sent to the network-policy validator can no longer hang and kill the controller, `%00` in a URL is a `400`, and the schedules, alerts, `machinactl`, HA, compliance and keyboard/contrast fixes from the final test sweep are in. Earlier in this release, `./machinactl deploy` builds the web UI too (`--no-web` opts out). A daemon-only
install shows one "Single-host mode" notice instead of failing platform requests. The audit log filters by date range and
outcome, the VM list filters by state and also searches guest IPs and tags, API errors are more precise (deleting an unknown
VM is `404`; a missing host tool is `501`), and responses carry browser security headers.
[Changelog →](CHANGELOG.md)

**v0.4.0 / v0.4.1: OpenStack compatibility.** Keystone v3 / Nova v2.1 / Glance v2 / Cinder v3 / Neutron v2.0 façades on the controller, a first-party OpenStack importer (verified against a mock only, not a production OpenStack cloud), VM QoS policies pushed to the eBPF edge, and cloud-fabric `igw` / `nat` / `transit` routes. See [cloud-openstack-api.md](docs/cloud-openstack-api.md) and the [changelog](CHANGELOG.md).

**v0.3.2 — FluxVM day two, same UI as libvirt.** Create a QEMU guest on FluxVM, open **browser VNC** (ws-ticket proxy),
attach and grow a data disk, snapshot, backup, clone/rename, Secure Boot/TPM and fleet snap/backup — without leaving the
Machina VM list. Hands-on: [Tutorial 07](docs/tutorials/07-fluxvm-day-two.md) · [site walkthrough](https://zyvorai.github.io/zyvor-machina/docs/getting-started/fluxvm-day-two) · [guide](docs/fluxvm.md). Live-checked A+B **35/35** on a real host.

**Zyra decision tools.** Change review, scheduled fleet digest, postmortem and a migration order advisor that uses the
convergence oracle. [Zyra on the site →](https://zyvorai.github.io/zyvor-machina/docs/operations/zyra-ai)

---

## Machina for Mac (30-day trial)

| | |
| --- | --- |
| **Get it** | [Machina 0.5.0](https://github.com/zyvorai/zyvor-machina/releases/tag/macos-v0.5.0): `Machina-0.5.0.dmg` (SHA-256 `d1f93689c2873746173d0044a3553e524eae0617937ec38f81941661e6408600`) |
| **Trial key** | The app runs without a key. For a 30-day trial key, email **sales@zyvor.dev**; to keep using it afterwards, get a licence at [zyvor.dev/buy](https://zyvor.dev/buy#machina-mac) (USD 40 per Mac per year, or INR 3,999 in India incl. 18% GST). The app checks the signed key (`ZYV1.`) offline. The 30-day trial applies to the paid production licence and support; no data is lost when it ends. |
| **Requirements** | Apple silicon, macOS 15 or later |
| **Notarized** | Signed with a Developer ID and notarized by Apple |

The Mac app is a native client for a Machina daemon and fleet controller. Its source is in a private repository; the server in this repository is source-available under the [Zyvor Production Licence v2.0](LICENSE).

---

## Develop

The Rust workspace needs Linux libvirt headers; build on Linux (or use `deploy-remote.sh --remote-build` from a Mac). `machina-core` does not compile on macOS. The controller also has a path dependency on the sibling [zyvor-guestkit](https://github.com/zyvorai/zyvor-guestkit) repository (`controller/Cargo.toml` points at `../../guestkit`): check it out as a directory named `guestkit` next to the `machina` directory, at the commit CI pins (`c96f87dd1794df41796b9d02a71680ee5fcdbebe`, guestkit 1.3.1, as in `Cargo.lock`; see `.github/workflows/ci.yml`), or `cargo` cannot load the workspace. `deploy-remote.sh` rsyncs `../guestkit` to the server when it finds it. The web UI builds anywhere (`npm ci`, `npm test` and `npm run build` pass on macOS).

```bash
make build && make test && make lint       # Rust workspace (Linux); `make test` also runs the web vitest suite
make bpf-deps                              # eBPF toolchain: nightly + bpf-linker
sudo make bpf-test                         # eBPF netns smoke (veths only)
cd web && npm install && npm run dev       # UI on :3000, proxied to a daemon on :5092
cd web && npm test && npm run build        # vitest + typecheck + bundle
```

Start with [Engineering onboarding](docs/ENGINEERING_ONBOARDING.md); architecture and conventions are in [CLAUDE.md](CLAUDE.md).

---

## Part of the Zyvor stack

| Product | Role |
|---|---|
| **Machina** | Private cloud on KVM: VMs, fleet, Fleet Cloud, native eBPF, Zyra AI |
| **Atlas** | Storage control plane (Ceph/NFS/ZFS) for VM disks, snapshots, backups |
| **GuestKit** | In-guest agent, offline inspection, per-container eBPF policy |
| **hyper2kvm** | VM migration into KVM |
| **FluxVM** | Second VM backend next to libvirt (QEMU, Cloud Hypervisor, Firecracker, flux-vm); Machina talks to its `fluxvm-api`, [guide](docs/fluxvm.md) |

→ [zyvor.dev](https://zyvor.dev)

---

## License

Machina is source-available under the **[Zyvor Production Licence v2.0](LICENSE)** (SPDX `LicenseRef-Zyvor-Production-2.0`).

- A 30-day trial is available on request from sales@zyvor.dev (a paid evaluation Order at no charge); production and any other use needs a paid Order.
- **Production use** requires a paid Order, an annual enterprise subscription: USD 300 per CPU socket per year worldwide (excl. tax) or INR 29,699 per CPU socket per year in India (incl. 18% GST). Machina for Mac (the native client) is USD 40 per Mac per year worldwide or INR 3,999 in India; the team price is USD 34 / INR 3,399 per Mac with a minimum of 5 Macs (USD 169 / INR 16,995), by invoice. Prices: INR incl. 18% GST in India; US dollars excl. tax elsewhere (VAT, GST or sales tax added where applicable). Pay online by UPI, card or netbanking where a buy page exists; international cards work (charged in rupees). Orders of USD 5,000 or more and quotes are invoiced in USD through Skydo. Custom pricing: contact [sales@zyvor.dev](mailto:sales@zyvor.dev). Buy or get a quote: [zyvor.dev/buy](https://zyvor.dev/buy#machina). Plans, support levels and terms: [SUBSCRIPTION-MODEL.md](docs/SUBSCRIPTION-MODEL.md) · [licensing model](docs/legal/LICENSING-MODEL.md).

Contributions are welcome under the same license; see [CONTRIBUTING.md](CONTRIBUTING.md). Report vulnerabilities privately per [SECURITY.md](SECURITY.md).

---

<div align="center">

### Ready to run your own cloud?

[![Book a demo](https://img.shields.io/badge/Book_a_demo-0071e3?style=for-the-badge)](https://zyvor.dev/schedule?utm_source=github&utm_medium=machina&utm_campaign=readme_footer)
[![30-day PoC](https://img.shields.io/badge/Start_a_30--day_PoC-000000?style=for-the-badge)](https://zyvor.dev/poc?utm_source=github&utm_medium=machina&utm_campaign=readme_footer)
[![Star on GitHub](https://img.shields.io/github/stars/zyvorai/zyvor-machina?style=for-the-badge&logo=github&label=Star&color=2997ff)](https://github.com/zyvorai/zyvor-machina)

</div>
