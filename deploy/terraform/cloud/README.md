# Machina on AWS, Google Cloud and Azure (Terraform / OpenTofu)

Three self-contained modules, one per cloud, that create a network, a controller and N compute nodes, with the firewall limited to the ports Machina uses. Pick the directory for your cloud:

| Module | Creates |
|---|---|
| [`aws/`](aws) | VPC, subnet, internet gateway, security groups, Elastic IP, controller + nodes (nested virtualization enabled on virtual types), encrypted gp3 volumes, IMDSv2-only |
| [`gcp/`](gcp) | VPC network and subnet, firewall rules, Cloud NAT, static address, controller + nodes (`enable_nested_virtualization`, min CPU platform), data disks |
| [`azure/`](azure) | resource group, VNet, NSGs, static public IP, controller + nodes (nested-capable size), managed data disks |

> **Status: validated only.** `tofu validate` passes for all three (CI job `cloud-terraform`). **Nothing here has been planned or applied against a real cloud account**: no cloud credentials were available. Treat the first apply as a test, in an account where mistakes are cheap. See claim C79 in [../../../docs/claims.md](../../../docs/claims.md).

> **Cost.** Instances, disks and a public IP are billed from `apply` to `destroy`. The defaults (a 4 vCPU nested-capable node plus a 2 vCPU controller plus 100 GB data disks) are not free. Run `terraform destroy` when done; each module prints a `destroy_note`. Check your provider's price calculator for your region before applying.

## Use

```bash
cd deploy/terraform/cloud/aws          # or gcp, azure
cp terraform.tfvars.example terraform.tfvars   # edit: your IP, your key, your zone
tofu init && tofu plan && tofu apply   # or terraform

# about 5 minutes later, when the controller finished its first boot:
$(tofu output -raw join_nodes_command)  # = scripts/cloud/join-nodes.sh --controller ... --nodes ...
ssh <controller_ssh output> sudo machinactl show-login     # console URL, user and the generated password
```

Credentials for the provider come from your normal environment (AWS profile or SSO, `gcloud auth application-default login`, `az login`). Nothing in these modules asks for or stores them.

## What is deliberately restrictive

- **No world-open admin ports.** `ssh_cidrs` and `ui_cidrs` are required variables with **no default**, and the value `0.0.0.0/0` (also `::/0`, and `*`/`Internet` on Azure) is refused by a validation rule. Use your own address, a VPN range or a bastion range.
- Only these ports are opened:

  | Port | From | Why |
  |---|---|---|
  | 22/tcp | `ssh_cidrs` to the controller; controller to nodes | admin SSH; the join script reaches nodes through the controller, so nodes have no public address |
  | 5092/tcp | `ui_cidrs` to the controller | web console and daemon API |
  | 5094/tcp | nodes (inside the network) to the controller; plus `join_cidrs` if you set it | the pinned join listener |
  | 50051-50052/tcp | controller to nodes | agent gRPC and console proxy |
  | 51871/udp | node to node | `machina-wg` overlay |
  | 4250/tcp, 49152-49215/tcp | node to node | VM network-policy mutual auth; libvirt live-migration data |

  The controller API (5093) stays on loopback behind the daemon's proxy and is never opened. Ports are from [docs/INSTALL.md](../../../docs/INSTALL.md), [docs/QUICKSTART.md](../../../docs/QUICKSTART.md) and [docs/ebpf/vm-network-policy.md](../../../docs/ebpf/vm-network-policy.md).
- **Metadata service locked down as far as Terraform can.** AWS instances require IMDSv2 with hop limit 1 (a guest NATed through the node adds a hop, so the token and metadata responses do not reach it) and carry no instance role. GCP instances get an empty service-account scope list, so a token read from the metadata server is useless against Google APIs, and no project-wide SSH keys; the metadata server itself is still reachable from a NATed guest unless you block it on the host. Azure instances have no managed identity, so there is no token to steal; instance data is still readable. The host-side block (nftables) is described in `docs/cloud/hardening.md` (stage 4).
- Disks are encrypted where the cloud lets Terraform say so (AWS: yes; GCP and Azure encrypt at rest by default with platform keys).

## How the join works without secrets in state or user-data

A join token in user-data, in the instance definition or in Terraform state sits there in clear for as long as those exist, and any process on the instance (a guest escaping NAT, an SSRF in a service) can read user-data from the metadata service. So:

1. `terraform apply` creates machines. The controller's first-boot script contains **no secret**: it downloads the release tarball, verifies it against the published `SHA256SUMS-<arch>`, runs `install.sh --all`, turns on the join listener, publishes the agent. The admin password is generated on the machine and never leaves it. The node first-boot script only prepares the machine and probes `/dev/kvm`.
2. `scripts/cloud/join-nodes.sh` (the `join_nodes_command` output) then mints **one single-use token per node** on the controller over SSH (1 hour lifetime, the existing enrolment flow) and sends it to the node **over SSH on stdin**: it appears in no state file, no user-data, no process argument list and no log. The node installs libvirt/QEMU, fetches the agent from the controller, **pins the controller CA by fingerprint** and receives its own certificate: the agent then talks mutual TLS. Nothing is shared fleet-wide.

The older `deploy/terraform/join-nodes` module does hold the token in state (its README says so); these modules do not use it.

Honest limits: the SSH host key of a new machine is accepted on first use (`StrictHostKeyChecking=accept-new`); verify fingerprints from the cloud console if that matters to you. The release tarball is checked against the checksum file from the same download location, which detects corruption, not a compromised release host.

## Variables worth knowing

`agent_count`, `agent_instance_type` / `agent_machine_type` / `agent_vm_size` (**must support nested virtualization or be bare metal**, see [../../../docs/cloud/readiness.md](../../../docs/cloud/readiness.md) for what each provider documents), `data_volume_gb` (extra disk per node for VM images: format and mount it at `/var/lib/libvirt/images` before creating VMs, see the provider page), `machina_version`, `join_cidrs`. Everything has a description in `variables.tf`.

## Prove it on a real instance

After the join, on any node:

```bash
git clone https://github.com/zyvorai/zyvor-machina && cd zyvor-machina
sudo scripts/cloud/qualify.sh       # readiness, services, a CirrOS VM under nested KVM, snapshot, backup
```

It writes `qualify.json` and `cloud-check.json`; attach them to the claim row when you run it for real. It creates no cloud resources and removes its test VM on exit.

## Not covered here

Controller high availability, PostgreSQL, TLS certificates from your CA, shared storage between nodes (clouds do not offer it the way a SAN does: live migration must move storage or stay off, see stage 3), and arm64 guests in `qualify.sh`.
