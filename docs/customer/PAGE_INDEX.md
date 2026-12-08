# Machina — Complete page index

Every primary navigable dashboard route.

_Generated: 2026-12-08 · 118 routes_

Regenerate: `node scripts/customer-docs/generate-page-index.mjs`

## Core

| Page | Route | Purpose | Guide |
|------|-------|---------|-------|
| Dashboard | `/` | Host dashboard — VM inventory pulse, Vessel container shortcuts when Podman/Docker is connected, and quick links. | [Open](pages/core/home.md) |
| Virtual Machines | `/vms` | Virtual machine inventory for this libvirt host. | [Open](pages/core/vms.md) |
| Create VM | `/create` | Create a new libvirt VM. | [Open](pages/core/create.md) |
| Import VM | `/import` | Turn an existing disk image into a VM on this host. | [Open](pages/core/import.md) |
| Sprites | `/sprites` | Instant, disposable sandbox VMs — boot on libvirt/QEMU, Cloud Hypervisor, or Firecracker, TTL-reaped automatically, no persistent state. | [Open](pages/core/sprites.md) |
| Fleet | `/fleet` | Other Machina hosts added as peers: their VMs in one list, and placement suggestions for new ones. | [Open](pages/core/fleet.md) |
| Host SSH | `/host-ssh` | A browser SSH session on the hypervisor itself. | [Open](pages/core/host-ssh.md) |
| Capabilities | `/capabilities` | What this host's virtualisation stack supports: CPU architecture, features and system details. | [Open](pages/core/capabilities.md) |
| Node Devices | `/devices` | The PCI and USB devices on this host, for example before passing one through to a VM. | [Open](pages/core/devices.md) |
| Services | `/services` | Start, stop and enable systemd services on the host, and read their logs. | [Open](pages/core/services.md) |

## Platform

| Page | Route | Purpose | Guide |
|------|-------|---------|-------|
| Overview | `/platform` | Overview — multi-host platform overview. | [Open](pages/platform/platform.md) |
| Virtual Machines | `/platform/vms` | Fleet VM finder across enrolled hosts. | [Open](pages/platform/platform-vms.md) |
| Hosts | `/platform/hosts` | Every hypervisor enrolled with the controller: online/offline state, agent heartbeat, capacity and the VMs it runs. | [Open](pages/platform/platform-hosts.md) |
| Virtual Machines | `/platform/hosts/finder` | Virtual Machines: opens the fleet VM list in its topology lens (/platform/vms?lens=topology) to find any VM by host, network or name. | [Open](pages/platform/platform-hosts-finder.md) |
| Applications | `/platform/applications` | Group VMs that form one application, then start, stop or back them up together. | [Open](pages/platform/platform-applications.md) |
| Launchpad (Overview) | `/platform/launchpad` | Launchpad tiles live on Overview (`/platform`) — there is no separate `/platform/launchpad` route. | [Open](pages/platform/platform-launchpad.md) |
| Datacenter View | `/platform/datacenter` | The hosts the controller manages, in one inventory. | [Open](pages/platform/platform-datacenter.md) |
| Storage | `/platform/storage` | Disks, pools, tiers and backup targets across hosts. | [Open](pages/platform/platform-storage.md) |
| Storage (Atlas) | `/platform/storage-atlas` | VM storage provided by Atlas (Ceph, NFS or ZFS). | [Open](pages/platform/platform-storage-atlas.md) |
| Storage Tiers | `/platform/storage-tiers` | Define the storage tiers that pools belong to. | [Open](pages/platform/platform-storage-tiers.md) |
| vGPU Partitions | `/platform/vgpu` | vGPU Partitions — split a GPU into mediated-device partitions, give each to a VM, and see which VMs are pinned to a host by one. Page at `/platform/vgpu`. | [Open](pages/platform/platform-vgpu.md) |
| Networks | `/platform/networks` | The fleet network pane: libvirt networks across hosts, overlay segments with east-west policy, and IPAM pools that hand out addresses from a segment CIDR. | [Open](pages/platform/platform-networks.md) |
| Images & ISOs | `/platform/content` | ISOs and images, with an approval step before people can use them. | [Open](pages/platform/platform-content.md) |
| Templates | `/platform/templates` | VM templates you can launch from. | [Open](pages/platform/platform-templates.md) |
| Cloud-Init | `/platform/cloud-init` | Write and validate cloud-init configuration. | [Open](pages/platform/platform-cloud-init.md) |
| Create ISO | `/platform/create-iso` | Create a VM that installs from an approved ISO. | [Open](pages/platform/platform-create-iso.md) |
| Bare Metal | `/platform/baremetal` | Take physical servers from a BMC address to joined hypervisor hosts: register or discover them, commission them, keep a pool by zone, deploy an OS image, and watch them join. | [Open](pages/platform/platform-baremetal.md) |
| Migration Assistant | `/platform/migration` | Migration Radar: bring VMs into Machina from OVF/OVA, VMDK or cloud images. | [Open](pages/platform/platform-migration.md) |
| VM Builder | `/platform/vm-builder` | Describe the VM you need and get a suggested configuration to create. | [Open](pages/platform/platform-vm-builder.md) |
| Advanced Create | `/platform/create-advanced` | Install a VM with your own virt-install path or URL. | [Open](pages/platform/platform-create-advanced.md) |
| Blueprints | `/platform/blueprints` | Saved actions you can run across a set of VMs. | [Open](pages/platform/platform-blueprints.md) |
| Tasks | `/platform/tasks` | The controller's orchestration queue. | [Open](pages/platform/platform-tasks.md) |
| Network Map | `/platform/network-canvas` | A map of the network, for following the path between two points. | [Open](pages/platform/platform-network-canvas.md) |
| Security Operations | `/platform/soc` | Security alerts, detections, attack surface and integrations. | [Open](pages/platform/platform-soc.md) |
| Policy | `/platform/policy` | Quotas and policy rules. | [Open](pages/platform/platform-policy.md) |
| Webhooks | `/platform/webhooks` | Send events to your own endpoints and check the deliveries. | [Open](pages/platform/platform-webhooks.md) |
| Backup & Restore | `/platform/backups` | Fleet backups: a timeline of backup runs, backup destinations (NFS, S3/MinIO or local), recurring schedules by project or tag, and one-off backups of a single VM. | [Open](pages/platform/platform-backups.md) |
| Fleet Snapshots | `/platform/fleet-snapshots` | Scheduled snapshots for VMs chosen by project or tag. | [Open](pages/platform/platform-fleet-snapshots.md) |
| Backup Replication | `/platform/backup-replication` | Backup Replication — copy completed backups to an S3-compatible store at another site, see which copies are verified, and fetch one back onto a host. Page at `/platform/backup-replication`. | [Open](pages/platform/platform-backup-replication.md) |
| Failure Domains | `/platform/failure-domains` | Failure Domains — racks defined by host site and rack labels, and whether HA could re-home each rack if it were lost. Page at `/platform/failure-domains`. | [Open](pages/platform/platform-failure-domains.md) |
| Kubernetes Clusters | `/platform/k8s-clusters` | Kubernetes Clusters — create, scale, upgrade and delete k3s clusters across enrolled hosts (opt-in on the controller and each host). Page at `/platform/k8s-clusters`. | [Open](pages/platform/platform-k8s-clusters.md) |
| Desktop Pools | `/platform/desktop-pools` | Desktop Pools — clone a template VM into numbered desktops, check one out per user and recycle it on release. Page at `/platform/desktop-pools`. | [Open](pages/platform/platform-desktop-pools.md) |
| Migration Waves | `/platform/migration-waves` | Migration Waves — plan a batch of VMs for Transiva, start them a few at a time, follow each job and record cutover. Page at `/platform/migration-waves`. | [Open](pages/platform/platform-migration-waves.md) |
| Disaster Recovery | `/platform/placement` | Placement suggestions, migrations, fencing and high availability events. | [Open](pages/platform/platform-placement.md) |
| High Availability | `/platform/ha` | Fleet high availability: which hosts are healthy, fence events, and HA restarts of VMs from failed hosts. | [Open](pages/platform/platform-ha.md) |
| Agent Upgrades | `/platform/upgrade` | Version compatibility between the controller and host agents (controller version, minimum and recommended agent) and a per-host Upgrade Agent action. | [Open](pages/platform/platform-upgrade.md) |
| Maintenance | `/platform/maintenance` | Plan maintenance windows and apply host upgrades. | [Open](pages/platform/platform-maintenance.md) |
| Recommendations | `/platform/recommendations` | Suggested improvements that you can act on or dismiss. | [Open](pages/platform/platform-recommendations.md) |
| Alerts | `/platform/notifications` | Alerts that need attention, with a link to act on each one. | [Open](pages/platform/platform-notifications.md) |
| Alert Rules | `/platform/alert-rules` | Threshold alert rules on VM CPU and memory: notify (via Alerts / webhooks) when a metric crosses a bound. | [Open](pages/platform/platform-alert-rules.md) |
| Scheduled Jobs | `/platform/scheduled-jobs` | Recurring controller operations from a whitelist, for example periodic host inventory refresh. | [Open](pages/platform/platform-scheduled-jobs.md) |
| Observability | `/platform/observability` | Service level objectives and API traces. | [Open](pages/platform/platform-observability.md) |
| Monitoring | `/platform/activity` | Live CPU, memory and pressure for VMs and hosts. | [Open](pages/platform/platform-activity.md) |
| Topology | `/platform/topology` | A graph of hosts and networks. | [Open](pages/platform/platform-topology.md) |
| Reports | `/platform/reports` | Runbooks and reports, with CSV, HTML and PDF export. | [Open](pages/platform/platform-reports.md) |
| GPUs | `/platform/gpu` | The GPUs in the fleet and which host has them. | [Open](pages/platform/platform-gpu.md) |
| Settings | `/platform/settings` | One hub for platform configuration: general and cluster preferences, identity and SSO, users and groups, API keys, AI providers, Zyra, network, policy and quotas, webhooks, reports, console, keychain and updates. | [Open](pages/platform/platform-settings.md) |
| Users & Groups | `/platform/users` | Add and remove users and their workspaces. | [Open](pages/platform/platform-users.md) |
| Projects | `/platform/projects` | Projects that group VMs. | [Open](pages/platform/platform-projects.md) |
| Add Host | `/platform/enroll` | Join new KVM hypervisors to the control plane. | [Open](pages/platform/platform-enroll.md) |
| API Keys | `/platform/api-keys` | Keys for scripts and CI. | [Open](pages/platform/platform-api-keys.md) |
| Marketplace | `/platform/marketplace` | Install and review plugins. | [Open](pages/platform/platform-marketplace.md) |
| AI Providers | `/platform/ai-providers` | The language model providers Zyra can use. | [Open](pages/platform/platform-ai-providers.md) |
| Enterprise Features | `/platform/enterprise` | Secret providers, FIPS and related policies. | [Open](pages/platform/platform-enterprise.md) |
| Developer Hub | `/platform/developer` | The API description, SDK and Terraform pointers, and an API console. | [Open](pages/platform/platform-developer.md) |
| Support | `/platform/support` | Download a support bundle. | [Open](pages/platform/platform-support.md) |
| Event Log | `/platform/events` | Audit entries, events and tasks from the controller, in one filterable list. | [Open](pages/platform/platform-events.md) |
| Settings | `/settings` | Daemon and UI settings, including Fleet Cloud wiring. | [Open](pages/platform/settings.md) |
| API Docs | `/api-docs` | API Docs — Platform surface. | [Open](pages/platform/api-docs.md) |

## Platform / Security

| Page | Route | Purpose | Guide |
|------|-------|---------|-------|
| Zyra AI | `/platform/zyra` | Zyra AI assistant for Machina operations. | [Open](pages/platform-security/platform-zyra.md) |
| Configure Zyra | `/platform/zyra/configure` | Zyra's settings: air-gapped mode, memory and prompts. | [Open](pages/platform-security/platform-zyra-configure.md) |
| Security Center | `/platform/zeus/security` | Fleet security overview: the infrastructure security graph, critical findings, natural-language event search, and the eBPF sensor matrix showing `machina-bpfd` on every host as reported through its agent. | [Open](pages/platform-security/platform-zeus-security.md) |
| Native eBPF | `/platform/zyra/security/native-bpf` | Native eBPF: per-host machina-bpfd status, observe/enforce mode under a lease, deny/allow policies, flows, DNS, L7, load balancing, CNI and guest policy across 22 tabs. | [Open](pages/platform-security/platform-zyra-security-native-bpf.md) |
| Incidents | `/platform/zyra/incidents` | Open incidents, with their runbooks and pending approvals. | [Open](pages/platform-security/platform-zyra-incidents.md) |
| Approvals | `/platform/zyra/approvals` | Changes Zyra has proposed that are waiting for a person to approve or deny. | [Open](pages/platform-security/platform-zyra-approvals.md) |
| Rightsizing | `/platform/zyra/rightsizing` | VMs that look too large or too small, with a resize you can queue. | [Open](pages/platform-security/platform-zyra-rightsizing.md) |
| VM Network Policies | `/platform/zyra/security/network-policies` |  | [Open](pages/platform-security/platform-zyra-security-network-policies.md) |

## Infrastructure

| Page | Route | Purpose | Guide |
|------|-------|---------|-------|
| Storage Pools | `/storage` | Storage pools and their volumes: create, clone and resize. | [Open](pages/infrastructure/storage.md) |
| Disk Images | `/disk-images` | The disk images found on this host, ready to create or import a VM from. | [Open](pages/infrastructure/disk-images.md) |
| Snapshots | `/snapshots` | Create, revert to and delete VM snapshots. | [Open](pages/infrastructure/snapshots.md) |
| Snapshot Backups | `/backups` | Back up VMs, on demand or on a schedule, and verify the checksums. | [Open](pages/infrastructure/backups.md) |
| Networks | `/networks` | libvirt virtual networks: create, start, stop and edit them. | [Open](pages/infrastructure/networks.md) |
| Network Filters | `/nwfilters` | libvirt network filters, which restrict the traffic a VM may send and receive. | [Open](pages/infrastructure/nwfilters.md) |
| Host Networking | `/host-networking` | The host's bridges, routes, DNS and firewall rules. | [Open](pages/infrastructure/host-networking.md) |
| Secrets | `/secrets` | libvirt secrets, such as storage credentials. | [Open](pages/infrastructure/secrets.md) |
| Containers | `/containers` | Local Podman/Docker containers via Vessel — list, create, lifecycle, and live stats on this host. | [Open](pages/infrastructure/containers.md) |
| Container Pods | `/containers/pods` | Podman pods via Vessel — create and manage shared-namespace container groups (not Kubernetes pods). | [Open](pages/infrastructure/containers-pods.md) |

## Kubernetes

| Page | Route | Purpose | Guide |
|------|-------|---------|-------|
| Kubernetes | `/k8s` | The state of the cluster and its nodes. | [Open](pages/kubernetes/k8s.md) |
| K8s Workloads | `/k8s/workloads` | Deployments, pods and services: scale, restart, apply and delete. | [Open](pages/kubernetes/k8s-workloads.md) |
| Kata + Cloud Hypervisor | `/k8s/kata` | Set up Kata Containers with Cloud Hypervisor so that pods run inside lightweight VMs. | [Open](pages/kubernetes/k8s-kata.md) |

## Fleet Cloud

| Page | Route | Purpose | Guide |
|------|-------|---------|-------|
| Overview | `/fleet-cloud` | The starting point for self-service instances, images and volumes. | [Open](pages/fleet-cloud/fleet-cloud.md) |
| Instances | `/fleet-cloud/instances` | List instances by project, start, stop and reboot them, and open their consoles. | [Open](pages/fleet-cloud/fleet-cloud-instances.md) |
| Create Instance | `/fleet-cloud/create` | Launch an instance from an image, a flavor, a network, a key pair and security groups. | [Open](pages/fleet-cloud/fleet-cloud-create.md) |
| Server Groups | `/fleet-cloud/server-groups` | Keep related instances together, or apart on different hosts. | [Open](pages/fleet-cloud/fleet-cloud-server-groups.md) |
| Keypairs | `/fleet-cloud/keypairs` | SSH public keys that can be placed on new instances. | [Open](pages/fleet-cloud/fleet-cloud-keypairs.md) |
| Flavors | `/fleet-cloud/flavors` | The instance sizes (vCPUs, memory, disk) people can choose from. | [Open](pages/fleet-cloud/fleet-cloud-flavors.md) |
| VM QoS | `/fleet-cloud/qos` | Bandwidth and rate limits for VM network traffic. | [Open](pages/fleet-cloud/fleet-cloud-qos.md) |
| Volumes | `/fleet-cloud/volumes` | Create disks and attach them to instances. | [Open](pages/fleet-cloud/fleet-cloud-volumes.md) |
| Volume Snapshots | `/fleet-cloud/volume-snapshots` | Take and delete point-in-time copies of volumes. | [Open](pages/fleet-cloud/fleet-cloud-volume-snapshots.md) |
| Images | `/fleet-cloud/images` | The images instances can boot from. | [Open](pages/fleet-cloud/fleet-cloud-images.md) |
| Networking | `/fleet-cloud/networking` | Create and delete instance networks and ports. | [Open](pages/fleet-cloud/fleet-cloud-networking.md) |
| Security Groups | `/fleet-cloud/security-groups` | Firewall rules that you attach to instances. | [Open](pages/fleet-cloud/fleet-cloud-security-groups.md) |
| Floating IPs | `/fleet-cloud/floating-ips` | Make a port on an instance reachable from outside, using port forwards. | [Open](pages/fleet-cloud/fleet-cloud-floating-ips.md) |
| Load Balancers | `/fleet-cloud/load-balancers` | Spread traffic across several instances. | [Open](pages/fleet-cloud/fleet-cloud-load-balancers.md) |
| Network Topology | `/fleet-cloud/topology` | A diagram of the networks and the instances on them. | [Open](pages/fleet-cloud/fleet-cloud-topology.md) |
| VPCs & elastic compute | `/fleet-cloud/vpcs` | Isolated subnets and desired-capacity instance groups. | [Open](pages/fleet-cloud/fleet-cloud-vpcs.md) |
| Heat Orchestration | `/fleet-cloud/heat` | Create and delete stacks: groups of resources described in one template. | [Open](pages/fleet-cloud/fleet-cloud-heat.md) |
| Identity | `/fleet-cloud/identity` | Create and enable the projects that group Fleet Cloud resources. | [Open](pages/fleet-cloud/fleet-cloud-identity.md) |
| Autopilot | `/fleet-cloud/autopilot` |  | [Open](pages/fleet-cloud/fleet-cloud-autopilot.md) |
| Game days | `/fleet-cloud/chaos` |  | [Open](pages/fleet-cloud/fleet-cloud-chaos.md) |
| Preemptible | `/fleet-cloud/preemptible` |  | [Open](pages/fleet-cloud/fleet-cloud-preemptible.md) |

## Monitoring

| Page | Route | Purpose | Guide |
|------|-------|---------|-------|
| Host Overview | `/node` | This host's CPU, memory and disk use, with history, processes and package upgrades. | [Open](pages/monitoring/node.md) |
| Live Metrics | `/events` | Live per-VM metrics charts. | [Open](pages/monitoring/events.md) |
| System Check | `/system-check` | Checks that the host is set up correctly and says what to fix. | [Open](pages/monitoring/system-check.md) |
| Daemon Jobs | `/jobs` | Long-running work on this host, such as downloads and image builds. | [Open](pages/monitoring/jobs.md) |
| System Logs | `/logs` | The system journal, filtered by service and priority. | [Open](pages/monitoring/logs.md) |
| Audit Log | `/audit` | A record of who did what. | [Open](pages/monitoring/audit.md) |
| Web Sessions | `/admin/sessions` | Who is signed in to the web console, with the option to revoke a session. | [Open](pages/monitoring/admin-sessions.md) |

## Related

- [Customer docs home](README.md)
- [Page-by-page guides](pages/README.md)
