# Page-by-page guides

Each guide says what the page is for, where to find it and what you can do there.

Every route is also listed in the [complete page index](../PAGE_INDEX.md).

## Core

| Page | What it covers |
|------|----------------|
| [Capabilities](core/capabilities.md) | What this host's virtualisation stack supports: CPU architecture, features and system details. |
| [Create new guest VM](core/create.md) | Create a new libvirt VM. |
| [Node Devices](core/devices.md) | The PCI and USB devices on this host, for example before passing one through to a VM. |
| [Fleet](core/fleet.md) | Other Machina hosts added as peers: their VMs in one list, and placement suggestions for new ones. |
| [Dashboard](core/home.md) | Host dashboard — VM inventory pulse, Vessel container shortcuts when Podman/Docker is connected, and quick links. |
| [SSH — hypervisor](core/host-ssh.md) | A browser SSH session on the hypervisor itself. |
| [Import guest VM](core/import.md) | Turn an existing disk image into a VM on this host. |
| [Systemd Services](core/services.md) | Start, stop and enable systemd services on the host, and read their logs. |
| [Sprites](core/sprites.md) | Instant, disposable sandbox VMs — boot on libvirt/QEMU, Cloud Hypervisor, or Firecracker, TTL-reaped automatically, no persistent state. |
| [VM detail: Guest policy](core/vm-guest-policy.md) | Restrict what individual containers inside a VM may do: which networks they reach, which programs they run, which devices they open and where they write. The rules are enforced inside the guest by GuestKit's agent (`guestkitd`) with its own eBPF programs. Machina sends them through the QEMU guest agent, so no network path into the guest is needed. |
| [Virtual Machines](core/vms.md) | Virtual machine inventory for this libvirt host. |

## Fleet Cloud

| Page | What it covers |
|------|----------------|
| [Autopilot](fleet-cloud/fleet-cloud-autopilot.md) | Autopilot is capacity management for Fleet Cloud: instance groups scale ahead of the daily or weekly rush, drain from their load balancer, and sleep instead of stopping; VMs are right-sized from their own history and hosts can be consolidated. |
| [Game days](fleet-cloud/fleet-cloud-chaos.md) | Game days inject faults into your own VMs under a lease: network latency and loss, partitions, slow disks and crashes. Health probes abort the run and lift every fault when the service suffers, and each step gets a report. |
| [Create Fleet Cloud instance](fleet-cloud/fleet-cloud-create.md) | Launch an instance from an image, a flavor, a network, a key pair and security groups. |
| [Flavors](fleet-cloud/fleet-cloud-flavors.md) | The instance sizes (vCPUs, memory, disk) people can choose from. |
| [Floating IPs](fleet-cloud/fleet-cloud-floating-ips.md) | Make a port on an instance reachable from outside, using port forwards. |
| [Heat Orchestration](fleet-cloud/fleet-cloud-heat.md) | Create and delete stacks: groups of resources described in one template. |
| [Identity](fleet-cloud/fleet-cloud-identity.md) | Create and enable the projects that group Fleet Cloud resources. |
| [Images](fleet-cloud/fleet-cloud-images.md) | The images instances can boot from. |
| [Fleet Cloud Instances](fleet-cloud/fleet-cloud-instances.md) | List instances by project, start, stop and reboot them, and open their consoles. |
| [SSH keypairs](fleet-cloud/fleet-cloud-keypairs.md) | SSH public keys that can be placed on new instances. |
| [Load Balancers](fleet-cloud/fleet-cloud-load-balancers.md) | Spread traffic across several instances. |
| [Networking](fleet-cloud/fleet-cloud-networking.md) | Create and delete instance networks and ports. |
| [Preemptible](fleet-cloud/fleet-cloud-preemptible.md) | Preemptible instances are VMs that can wait. When a host runs short of memory, the lowest-priority preemptible VMs are saved to disk instead of stopped, and they come back by themselves, lowest priority first, when there is room again. |
| [VM QoS](fleet-cloud/fleet-cloud-qos.md) | Bandwidth and rate limits for VM network traffic. |
| [Security Groups](fleet-cloud/fleet-cloud-security-groups.md) | Firewall rules that you attach to instances. |
| [Server Groups](fleet-cloud/fleet-cloud-server-groups.md) | Keep related instances together, or apart on different hosts. |
| [Network topology](fleet-cloud/fleet-cloud-topology.md) | A diagram of the networks and the instances on them. |
| [Volume Snapshots](fleet-cloud/fleet-cloud-volume-snapshots.md) | Take and delete point-in-time copies of volumes. |
| [Volumes](fleet-cloud/fleet-cloud-volumes.md) | Create disks and attach them to instances. |
| [VPCs and elastic compute](fleet-cloud/fleet-cloud-vpcs.md) |  |
| [Fleet Cloud](fleet-cloud/fleet-cloud.md) | The starting point for self-service instances, images and volumes. |

## Infrastructure

| Page | What it covers |
|------|----------------|
| [Backups (Snapshot Backups)](infrastructure/backups.md) | Back up VMs, on demand or on a schedule, and verify the checksums. |
| [Container Pods](infrastructure/containers-pods.md) | Podman pods via Vessel — create and manage shared-namespace container groups (not Kubernetes pods). |
| [Containers](infrastructure/containers.md) | Local Podman/Docker containers via Vessel — list, create, lifecycle, and live stats on this host. |
| [Disk Images](infrastructure/disk-images.md) | The disk images found on this host, ready to create or import a VM from. |
| [Host Networking](infrastructure/host-networking.md) | The host's bridges, routes, DNS and firewall rules. |
| [Networks](infrastructure/networks.md) | libvirt virtual networks: create, start, stop and edit them. |
| [Network Filters](infrastructure/nwfilters.md) | libvirt network filters, which restrict the traffic a VM may send and receive. |
| [Secrets](infrastructure/secrets.md) | libvirt secrets, such as storage credentials. |
| [Snapshots](infrastructure/snapshots.md) | Create, revert to and delete VM snapshots. |
| [Storage pools](infrastructure/storage.md) | Storage pools and their volumes: create, clone and resize. |

## Kubernetes

| Page | What it covers |
|------|----------------|
| [Kata + Cloud Hypervisor](kubernetes/k8s-kata.md) | Set up Kata Containers with Cloud Hypervisor so that pods run inside lightweight VMs. |
| [Kubernetes Workloads](kubernetes/k8s-workloads.md) | Deployments, pods and services: scale, restart, apply and delete. |
| [Kubernetes](kubernetes/k8s.md) | The state of the cluster and its nodes. |

## Monitoring

| Page | What it covers |
|------|----------------|
| [Web sessions](monitoring/admin-sessions.md) | Who is signed in to the web console, with the option to revoke a session. |
| [Audit Log](monitoring/audit.md) | A record of who did what. |
| [Live Metrics](monitoring/events.md) | Live per-VM metrics charts. |
| [Daemon Jobs](monitoring/jobs.md) | Long-running work on this host, such as downloads and image builds. |
| [System Logs](monitoring/logs.md) | The system journal, filtered by service and priority. |
| [Host overview](monitoring/node.md) | This host's CPU, memory and disk use, with history, processes and package upgrades. |
| [System Check](monitoring/system-check.md) | Checks that the host is set up correctly and says what to fix. |

## Platform

| Page | What it covers |
|------|----------------|
| [API Docs](platform/api-docs.md) | API Docs — Platform surface. |
| [Monitoring](platform/platform-activity.md) | Live CPU, memory and pressure for VMs and hosts. |
| [AI Providers](platform/platform-ai-providers.md) | The language model providers Zyra can use. |
| [Alert Rules](platform/platform-alert-rules.md) | Threshold alert rules on VM CPU and memory: notify (via Alerts / webhooks) when a metric crosses a bound. |
| [API keys](platform/platform-api-keys.md) | Keys for scripts and CI. A new key is shown once. |
| [Applications](platform/platform-applications.md) | Group VMs that form one application, then start, stop or back them up together. |
| [Backup Replication](platform/platform-backup-replication.md) | Backup Replication — copy completed backups to an S3-compatible store at another site, see which copies are verified, and fetch one back onto a host. Page at `/platform/backup-replication`. |
| [Backup & Restore](platform/platform-backups.md) | Fleet backups: a timeline of backup runs, backup destinations (NFS, S3/MinIO or local), recurring schedules by project or tag, and one-off backups of a single VM. |
| [Bare Metal](platform/platform-baremetal.md) | Take physical servers from a BMC address to joined hypervisor hosts: register or discover them, commission them, |
| [Blueprints](platform/platform-blueprints.md) | Saved actions you can run across a set of VMs. |
| [Cloud-Init](platform/platform-cloud-init.md) | Write and validate cloud-init configuration. |
| [Content Library](platform/platform-content.md) | ISOs and images, with an approval step before people can use them. |
| [Advanced VM install](platform/platform-create-advanced.md) | Install a VM with your own virt-install path or URL. |
| [Create VM from ISO](platform/platform-create-iso.md) | Create a VM that installs from an approved ISO. |
| [Datacenter](platform/platform-datacenter.md) | The hosts the controller manages, in one inventory. |
| [Desktop Pools](platform/platform-desktop-pools.md) | Desktop Pools — clone a template VM into numbered desktops, check one out per user and recycle it on release. Page at `/platform/desktop-pools`. |
| [Developer](platform/platform-developer.md) | The API description, SDK and Terraform pointers, and an API console. |
| [Host Enrollment](platform/platform-enroll.md) | Join new KVM hypervisors to the control plane. You generate a one-time join token here and run the install command on the new host; its `machina-agent` then registers with the controller. |
| [Enterprise Features](platform/platform-enterprise.md) | Secret providers, FIPS and related policies. |
| [Platform events](platform/platform-events.md) | Audit entries, events and tasks from the controller, in one filterable list. |
| [Failure Domains](platform/platform-failure-domains.md) | Failure Domains — racks defined by host site and rack labels, and whether HA could re-home each rack if it were lost. Page at `/platform/failure-domains`. |
| [Fleet snapshot schedules](platform/platform-fleet-snapshots.md) | Scheduled snapshots for VMs chosen by project or tag. |
| [GPUs](platform/platform-gpu.md) | The GPUs in the fleet and which host has them. |
| [High Availability](platform/platform-ha.md) | Fleet high availability: which hosts are healthy, fence events, and HA restarts of VMs from failed hosts. The controller fences a failed host before it restarts that host's VMs elsewhere, so a VM never runs twice. |
| [Virtual Machines](platform/platform-hosts-finder.md) | Virtual Machines: opens the fleet VM list in its topology lens (/platform/vms?lens=topology) to find any VM by host, network or name. |
| [Hosts](platform/platform-hosts.md) | Every hypervisor enrolled with the controller: online/offline state, agent heartbeat, capacity and the VMs it runs. This is where you start any host-level task in the fleet. |
| [Kubernetes Clusters](platform/platform-k8s-clusters.md) | Kubernetes Clusters — create, scale, upgrade and delete k3s clusters across enrolled hosts (opt-in on the controller and each host). Page at `/platform/k8s-clusters`. |
| [Launchpad (on Overview)](platform/platform-launchpad.md) | Launchpad tiles live on Overview (`/platform`) — there is no separate `/platform/launchpad` route. |
| [Maintenance](platform/platform-maintenance.md) | Plan maintenance windows and apply host upgrades. |
| [Marketplace](platform/platform-marketplace.md) | Install and review plugins. |
| [Migration Waves](platform/platform-migration-waves.md) | Migration Waves — plan a batch of VMs for Transiva, start them a few at a time, follow each job and record cutover. Page at `/platform/migration-waves`. |
| [Migration Assistant](platform/platform-migration.md) | Migration Radar: bring VMs into Machina from OVF/OVA, VMDK or cloud images. GuestKit checks disks offline before and after conversion. |
| [Network Map](platform/platform-network-canvas.md) | A map of the network, for following the path between two points. |
| [Networks](platform/platform-networks.md) | The fleet network pane: libvirt networks across hosts, overlay segments with east-west policy, and IPAM pools that hand out addresses from a segment CIDR. |
| [Alerts](platform/platform-notifications.md) | Alerts that need attention, with a link to act on each one. |
| [Observability](platform/platform-observability.md) | Service level objectives and API traces. |
| [Placement & HA](platform/platform-placement.md) | Placement suggestions, migrations, fencing and high availability events. |
| [Policy rules](platform/platform-policy.md) | Quotas and policy rules. |
| [Projects](platform/platform-projects.md) | Projects that group VMs. |
| [Recommendations](platform/platform-recommendations.md) | Suggested improvements that you can act on or dismiss. |
| [Runbook catalog](platform/platform-reports.md) | Runbooks and reports, with CSV, HTML and PDF export. |
| [Scheduled Jobs](platform/platform-scheduled-jobs.md) | Recurring controller operations from a whitelist, for example periodic host inventory refresh. |
| [Settings](platform/platform-settings.md) | One hub for platform configuration: general and cluster preferences, identity and SSO, users and groups, API keys, AI providers, Zyra, network, policy and quotas, webhooks, reports, console, keychain and updates. |
| [Security Operations Center](platform/platform-soc.md) | Security alerts, detections, attack surface and integrations. |
| [Storage (Atlas)](platform/platform-storage-atlas.md) | VM storage provided by Atlas (Ceph, NFS or ZFS). |
| [Storage Tiers](platform/platform-storage-tiers.md) | Define the storage tiers that pools belong to. |
| [Storage](platform/platform-storage.md) | Disks, pools, tiers and backup targets across hosts. |
| [Support Assistant](platform/platform-support.md) | Download a support bundle. |
| [Tasks](platform/platform-tasks.md) | The controller's orchestration queue. Every long-running operation (VM create, migrate, backup, agent upgrade, …) is a task with an operation name, status, progress and message. |
| [Marketplace (Templates)](platform/platform-templates.md) | VM templates you can launch from. |
| [Topology](platform/platform-topology.md) | A graph of hosts and networks. |
| [Agent Upgrades](platform/platform-upgrade.md) | Version compatibility between the controller and host agents (controller version, minimum and recommended agent) and a per-host Upgrade Agent action. |
| [Users & Groups](platform/platform-users.md) | Add and remove users and their workspaces. |
| [vGPU Partitions](platform/platform-vgpu.md) | vGPU Partitions — split a GPU into mediated-device partitions, give each to a VM, and see which VMs are pinned to a host by one. Page at `/platform/vgpu`. |
| [AI VM Builder](platform/platform-vm-builder.md) | Describe the VM you need and get a suggested configuration to create. |
| [Virtual Machines](platform/platform-vms.md) | Fleet VM finder across enrolled hosts. |
| [Webhooks](platform/platform-webhooks.md) | Send events to your own endpoints and check the deliveries. |
| [Overview](platform/platform.md) | Overview — multi-host platform overview. |
| [Settings](platform/settings.md) | Daemon and UI settings, including Fleet Cloud wiring. |

## Platform Security

| Page | What it covers |
|------|----------------|
| [Security Center](platform-security/platform-zeus-security.md) | Fleet security overview: the infrastructure security graph, critical findings, natural-language event search, and the eBPF sensor matrix showing `machina-bpfd` on every host as reported through its agent. |
| [Zyra Approvals](platform-security/platform-zyra-approvals.md) | Changes Zyra has proposed that are waiting for a person to approve or deny. |
| [Configure Zyra](platform-security/platform-zyra-configure.md) | Zyra's settings: air-gapped mode, memory and prompts. |
| [Incidents](platform-security/platform-zyra-incidents.md) | Open incidents, with their runbooks and pending approvals. |
| [VM Rightsizing](platform-security/platform-zyra-rightsizing.md) | VMs that look too large or too small, with a resize you can queue. |
| [Native eBPF](platform-security/platform-zyra-security-native-bpf.md) | Operate Machina's built-in eBPF datapath on a host. One root service, `machina-bpfd`, loads Machina's own kernel programs for flow visibility, policy enforcement, load balancing, DDoS protection, VM isolation and scheduling. This page is the console for it; there is no separate Cilium, Tetragon, Netra or PacketWolf agent to install. |
| [VM Network Policies](platform-security/platform-zyra-security-network-policies.md) | VM network policies decide which VM may talk to which, in both directions, using the CiliumNetworkPolicy schema. They compile into the eBPF edge Machina attaches to each VM's network interface; Cilium does not need to be installed. |
| [Zyra Assistant](platform-security/platform-zyra.md) | Zyra AI assistant for Machina operations. |

---

119 guides. Regenerate: `node scripts/customer-docs/generate-guide-index.mjs`.
