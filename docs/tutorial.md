# Tutorial: a first VM, a console, a fleet and backups

This walks through the first hour with Machina. It assumes you installed the daemon with [install.md](install.md) and can
sign in to `https://<host>:5092` with a Linux account.

## Create your first VM

1. Open the console and choose **Create VM** (`/create`).
2. Fill in the name, the number of virtual CPUs, memory and disk size, an install ISO and a network. The API defaults are
   1 vCPU, 1024 MB of memory, a 10 GB disk and the `default` libvirt network.
3. Create it, open the VM from the **Virtual Machines** list and press **Start**.

The ISO can be a path on the host, or one you uploaded from the browser: uploads are written to
`/var/lib/libvirt/images/isos` (see `iso_upload_dir` and `iso_upload_max_gib` in
[configuration](reference/configuration.md#libvirt)).

The same thing through the REST API (the console login sets a session cookie; `-k` accepts the self-signed certificate):

```bash
curl -sk -c jar -X POST https://HOST:5092/api/v1/auth/login \
     -H 'content-type: application/json' -d '{"username":"alice","password":"PASS"}'

curl -sk -b jar -X POST https://HOST:5092/api/v1/vms \
     -H 'content-type: application/json' \
     -d '{"name":"demo","vcpus":2,"memory_mb":2048,"disk_gb":20,"iso":"/var/lib/libvirt/images/isos/ubuntu.iso"}'

curl -sk -b jar -X POST https://HOST:5092/api/v1/vms/demo/start
curl -sk -b jar https://HOST:5092/api/v1/vms
```

To skip an installer, `cloud_init_user` and `cloud_init_ssh_pubkey` in the create request make Machina generate a
cloud-init seed ISO and attach it as a second CD-ROM. The full request is in the OpenAPI document: see [api.md](api.md).

## Open a console

Open the VM's page and use its console button. The daemon proxies the console itself, so no separate gateway is needed,
and it goes through the same roles and audit log as every other action:

- **VNC** (the default, in the browser through noVNC) or **SPICE**, chosen per VM with `graphics_type` at creation time;
- **serial**;
- **SSH**, a browser terminal. Hosts you may reach can be limited with `[ssh_terminal]` in
  [configuration](reference/configuration.md#ssh_terminal).

The console route for a VM is `/vms/<name>/consolehub`.

## Add a host to a fleet

A fleet is one controller plus an agent on every compute node. The controller must already be installed and have its join
listener switched on: [Let nodes join a fleet](install.md#let-nodes-join-a-fleet).

- **From the web:** Platform, Hosts, **Add machine** (`/platform/enroll`). Press **Create token**; the page shows the one
  command to run on the node, which carries a single-use token.
- **From the controller's command line:** `sudo machinactl host add user@node` (needs SSH and sudo on the node), or
  `sudo machinactl host add --file hosts.txt --parallel 8` for many nodes.
- **By hand on the node:** `sudo machina-agent join --controller https://<controller>:5093 --token <token>`.

The agent is downloaded from the controller, its checksums are verified, and the node pins the controller by its CA
fingerprint. Afterwards:

```bash
sudo machinactl host list                  # NAME ADDRESS STATE VMS CPU% AGENT VALIDATION
sudo machinactl host drain NODE            # move VMs off before maintenance; undrain to schedule again
sudo machinactl host remove NODE           # its token and certificate stop working
```

`deploy/` has an Ansible playbook, a cloud-init template, Terraform and a Compose demo that all use the same join command;
see [deploy/README.md](../deploy/README.md). `machinactl host add` also takes `--site`, `--rack`, `--tag`, `--network` and
`--pool` to label hosts as they join.

## Back up a VM

**In the console:** open **Backups** (`/backups`). The daemon's backup API behind it can run, schedule, verify, download and
restore backups (`/api/v1/backups`).

**From the command line on the host:**

```bash
sudo machinactl backup now         # run the VM backup immediately
sudo machinactl backup enable      # daily backup timer (02:00)
sudo machinactl backup status      # timer and storage info
sudo machinactl backup logs        # follow backup logs
```

Where backups go, how many are kept and whether disk images are included are set in `[backup]` in
[configuration](reference/configuration.md#backup) (defaults: `/var/lib/machina/backups`, keep 7, configs only; set
`with_disks = true` to include disks, or `nfs_target` for an NFS share). `scripts/backup.sh` is what the timer runs and
documents its own flags at the top of the file.

**The controller itself** is backed up separately, and you should do it before every upgrade:

```bash
sudo machinactl backup all
sudo machinactl restore /var/backups/machina/full/machina-full-<time>.tar.gz
```

Details are in [install.md](install.md#back-up-and-restore-the-controller).

## Where next

- [reference/configuration.md](reference/configuration.md): every setting in `/etc/machina/config.toml`.
- [api.md](api.md): the REST API and its OpenAPI documents.
- `./machinactl help`: every command, with examples per command.
