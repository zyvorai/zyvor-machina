# Machina in the cloud

Machina runs on AWS, Google Cloud and Azure instances (and any cloud-init cloud) as a single node or as a controller plus agents. Guests run under nested virtualization on a virtual instance type, or at full speed on a bare-metal type.

> Status: nothing here has been run on a real cloud. See the support matrix. Claims C77 to C80 in [../claims.md](../claims.md).

| Page | What it covers |
|---|---|
| [readiness.md](readiness.md) | `machinactl cloud check`, provider detection, labels in the fleet |
| [aws.md](aws.md), [gcp.md](gcp.md), [azure.md](azure.md), [generic.md](generic.md) | per-provider steps |
| [networking.md](networking.md) | NAT/routed guests, secondary IPs, MTU, firewall, storage, time, zones |
| [hardening.md](hardening.md) | IMDS exposure from guests, least privilege |
| [troubleshooting.md](troubleshooting.md) | symptoms and fixes |
| [../../deploy/terraform/cloud/README.md](../../deploy/terraform/cloud/README.md) | Terraform / OpenTofu modules |

## Support matrix

| Capability | Unit / fixture | `tofu validate` | Lab host (not a cloud) | Real cloud |
|---|---|---|---|---|
| Provider detection, metadata parsing | yes (fixtures derived from docs, not recorded) | n/a | shell check run, reports "not a cloud" | NOT run |
| Readiness checks (KVM, nested virt, time, MTU, bridge) | yes | n/a | yes | NOT run |
| Cloud facts in the fleet (hosts, filters, UI) | yes | n/a | no | NOT run |
| Terraform for AWS, GCP, Azure | n/a | yes | n/a | NOT run (no `plan` or `apply`) |
| Join of nodes with single-use tokens | stubbed ssh | n/a | no | NOT run |
| `qualify.sh` (VM, snapshot, backup) | stubbed | n/a | no | NOT run |
| Overlay MTU, zone failure domain, placement tags, migration storage check | yes (SQLite) | n/a | unit tests only | NOT run |
| PostgreSQL controller on these paths | no | n/a | no | NOT run |

To qualify on a real cloud:

```bash
cd deploy/terraform/cloud/aws          # or gcp, azure; edit terraform.tfvars first
tofu init && tofu apply
$(tofu output -raw join_nodes_command)
ssh <controller> sudo machinactl show-login
ssh <node> sudo scripts/cloud/qualify.sh   # then edit claims C77 to C80 with date, provider, type, version
tofu destroy
```
