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

  template       = "ubuntu-24.04@1.0.0"          # omit for a blank disk
  ssh_public_key = file("~/.ssh/id_ed25519.pub")
  # cloud_init_user = "ubuntu"
  # user_data       = file("cloud-init.yaml")
}

data "machina_hosts" "all" {}
data "machina_vms" "all" {}
data "machina_templates" "all" {}   # templates[*].ref is what `template` takes
```

| Kind | Name | Notes |
|------|------|-------|
| resource | `machina_vm` | create, read, import (`terraform import machina_vm.web <id>`), delete. See below for what an edit does. |
| data | `machina_hosts` | enrolled hosts |
| data | `machina_templates` | OS images, optionally only those `project = "…"` may use |
| data | `machina_vms` | machines, optionally `project = "…"` |

## What an edit does

| Argument | Changing it |
|----------|-------------|
| `desired_state` (`running`, `stopped`), `tags` | applied in place |
| `disk_size` (whole GiB) | a larger size grows the disk in place; a smaller one fails the plan |
| `name`, `project`, `vcpus`, `memory`, `storage_class`, `network` | replaces the machine |
| `host_id` | nothing: it places a new machine, and Terraform never moves one |
| `template`, `cloud_init_user`, `ssh_public_key`, `user_data` | fails the plan (see below) |

`vcpus`, `memory` or the host changed outside Terraform is reported as a warning and left alone. Use `-replace` to
rebuild the machine. "Outside Terraform" means the configuration still asks for what it asked for at the last apply
that changed the machine; so after editing it only to match such a change, going back to the old value is also just a
warning. Tags are compared only when the configuration sets `tags`; then other tags are removed.

## Image and first boot

`template` is the image the root disk is copied from, and `cloud_init_user`, `ssh_public_key` and `user_data` are
applied by the guest on first boot. Without a `template` the disk is blank and nothing reads the cloud-init settings.

- They are used **only when a machine is created**. The controller is not asked for them again, so changes made
  outside Terraform are not noticed.
- Changing one on an existing machine fails the plan. Give the machine a new `name` to build a new one (the old disk
  file stays).
- Adding one to a machine that exists (including one made by an earlier provider version, or imported) only records it,
  with a warning. Removing one changes nothing on the machine.
- Pin the version (`name@version`). A bare name picks the newest entry, and the automatic image download assumes `1.0.0`.
- A listed template may not be on a host yet. The controller downloads the bundled ones on first use; others have to be
  uploaded.
- An image larger than `disk_size` is not shrunk, so the disk is bigger than the configuration says. Growing it to a size
  below the real one is refused by the host.
- With only `ssh_public_key` set, the login user is `ubuntu`, whatever the image. A `users:` list in your own
  `user_data` overrides the user and key Machina adds.
- `user_data` is marked sensitive, which hides it from plan output. It is still in the Terraform state, on the host in the
  cloud-init ISO, and stored by the controller as written (`GET /api/v1/vms/{id}/spec` returns it).
- On the first plan after upgrading the provider, `-refresh=false` can show existing machines as "updated in-place" with
  no visible change. It only records that `user_data` is sensitive; a normal plan shows no changes.

## Disks are kept

The provider **never asks for disk files to be deleted**, and has no option to. Delete them on
the host, or delete the machine in Machina with disk deletion, when you no longer want the data.

The controller names a disk after the machine (`<name>.qcow2`). Without a `template` an existing file is reused. With
one, **the host deletes the existing file** and copies the image again, if no machine of that name is defined there. So
the provider refuses to do that:

- A change that would replace a machine under the same name while `template` is set fails the plan. To make the change
  and keep the disk, remove `template` from the configuration for that apply.
- Before creating from a `template`, the provider looks for `<name>.qcow2` in the storage pools of `host_id` (of every
  online host without one) and refuses if it is there, or if it cannot look: no active pool on the host, or a pool the
  controller has not discovered (**Storage pools → Discover**).
- `-replace` and tainted machines are only caught by that second check, which runs after the old machine is removed. Its
  disk is kept, and nothing is created until you remove `template` (to boot that disk) or move the file away.
- The check sees storage pools only. If the controller's disk directory (`/var/lib/libvirt/images` by default) is not
  a pool, a leftover disk there is **not** detected and is overwritten.
- The check covers only this provider. The controller itself does the same when it rebuilds a machine that has a
  template on a host where it is not defined, for example HA recovery with disks on shared storage.

Without a `template`:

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
