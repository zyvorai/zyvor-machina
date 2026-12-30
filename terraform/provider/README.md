# Terraform provider for Machina (`zyvor/machina`)

Manage machines as code. Built on the [Go SDK](../../sdk/go).

```hcl
terraform {
  required_providers { machina = { source = "zyvor/machina" } }
}

provider "machina" {
  url   = "https://10.0.0.5:5093"   # or $MACHINA_URL
  token = var.machina_api_key        # or $MACHINA_TOKEN (Settings → API keys, operator role or above)
  # insecure = true                  # self-signed controller certificate (lab only)
}

resource "machina_vm" "web" {
  name      = "web-1"
  vcpus     = 4
  memory    = "8Gi"
  disk_size = "40Gi"
  tags      = ["prod"]
}

data "machina_hosts" "all" {}
data "machina_vms" "all" {}
```

| Kind | Name | Notes |
|------|------|-------|
| resource | `machina_vm` | create, read, import (`terraform import machina_vm.web <id>`), delete. See below for what an edit does. |
| data | `machina_hosts` | enrolled hosts |
| data | `machina_vms` | machines, optionally `project = "…"` |

## What an edit does

| Argument | Changing it |
|----------|-------------|
| `desired_state` (`running`, `stopped`), `tags` | applied in place |
| `disk_size` (whole GiB) | a larger size grows the disk in place; a smaller one fails the plan |
| `name`, `project`, `vcpus`, `memory`, `storage_class`, `network` | replaces the machine |
| `host_id` | nothing: it places a new machine, and Terraform never moves one |

`vcpus`, `memory` or the host changed outside Terraform is reported as a warning and left alone. Use `-replace` to
rebuild the machine. "Outside Terraform" means the configuration still asks for what it asked for at the last apply
that changed the machine; so after editing it only to match such a change, going back to the old value is also just a
warning. Tags are compared only when the configuration sets `tags`; then other tags are removed.

## Disks are kept

Destroying or replacing a machine **never deletes its disk files**, and the provider has no option to. Delete them on
the host, or delete the machine in Machina with disk deletion, when you no longer want the data.

The controller names a disk after the machine (`<name>.qcow2`) and reuses an existing file. So:

- A replacement that keeps the name boots the same disk, with its data. Changing `disk_size` in the same apply fails
  the plan; do it in a second apply.
- A new machine with the name of a destroyed one boots the old disk, at its old size, whatever `disk_size` says. The
  same happens with `-replace` or a tainted machine when `disk_size` was also changed. Remove or rename the old file
  first.
- A replacement may be placed on a host that does not have the disk, where it starts with an empty one. Set `host_id`
  to keep it where it is, unless the disks are on shared storage. After a machine was moved, `-replace` builds on the
  configured `host_id`, so set it to the current host first.
- Renaming gives an empty disk. The old file stays.
- `storage_class` does not change where a local disk file is stored.

## Growing a disk

Only the virtual disk grows; extend the partition and filesystem inside the guest. The controller may take a safety
snapshot first. The provider grows the device `vda`, which is the root disk of machines Machina creates; check this
before changing `disk_size` on an imported machine. Its current size, storage class and network are not reported by
the controller, so the first values you write are recorded without being checked.

## Failures and limits

- If a create fails after the controller accepted it, the machine stays in state, marked tainted, and the next apply
  replaces it (keeping its disk). If it did come up, `terraform untaint` keeps it.
- Waits time out after 5 minutes for a guest to start or shut down and 30 minutes for a task. A guest that ignores the
  shutdown request is never powered off by the provider.
- Names are unique, so `create_before_destroy` does not work.
- Clusters that require approval for deleting machines refuse the provider's deletes.

## Build and try it locally

```bash
go build -o terraform-provider-machina .
cat > ~/.terraformrc <<EOF2
provider_installation {
  dev_overrides { "zyvor/machina" = "$PWD" }
  direct {}
}
EOF2
terraform plan   # skip `terraform init` when using dev_overrides
```

Verified against a lab host: plan, apply, a clean re-plan (no drift), and destroy of a throwaway machine.
Networks, storage pools and volumes are next; until then use the generic HTTP examples in `../machina`.

## Dependency status
`govulncheck` reports GO-2026-6443 (gRPC server panic on missing `:authority`/Host headers) as reachable through the
Terraform plugin server. It is fixed only in unreleased gRPC 1.85 dev builds, so we stay on the latest stable (1.84.0).
Exposure is minimal: the plugin's gRPC server listens on a local socket that only the Terraform process connects to.
Bump gRPC as soon as 1.85 is released.
