# Quickstart: a controller, a node, a VM

One path, copy-paste. Everything here uses commands that ship in the packages. Deeper detail: [INSTALL.md](INSTALL.md).

## What you can download today

The server release is [**Machina 0.5.3**](https://github.com/zyvorai/zyvor-machina/releases/tag/v0.5.3) (2026-12-16): one tarball per architecture (`machina-0.5.3-linux-amd64.tar.gz`, `-arm64`) holding the binaries, web UI, systemd units and `install.sh`, plus `SHA256SUMS-<arch>` and an SBOM. There are no `.deb`/`.rpm` files in the release. The Mac app is a separate release (`macos-v0.5.0`, a DMG: a native client for a daemon/controller you run elsewhere). To run the server you either

- download the tarball from the release above, unpack it and run `sudo ./install.sh --all` (see [INSTALL.md](INSTALL.md#air-gapped--offline-bundle)); then follow section 1 onwards, skipping the `apt install` line; or
- build from source on a Linux host ([below](#build-from-source-single-host)); or
- build `.deb`/`.rpm` packages yourself with `scripts/release/build-release.sh`.

Sections 1 to 5 assume the services are installed (from the tarball or from packages you built).

## 1. The controller (about 5 minutes)

On the machine that will manage the fleet (Ubuntu 22.04+, Debian 12+, RHEL/Rocky/Alma 9+ or Fedora):

```bash
sudo machina-preflight --role controller        # says exactly what to fix, if anything
sudo apt install ./machina_*_amd64.deb ./machina-controller_*_amd64.deb ./machina-agent_*_amd64.deb
#   RPM systems: sudo dnf install ./machina-*.rpm
sudo machinactl show-login                      # URL, user `admin` and the generated password (for the controller API, see below)
```

The controller keeps its state in embedded SQLite, which is right for a first cloud. For a large fleet or several controllers, choose PostgreSQL at install time (`scripts/install-platform.sh --database pod`) or later with `sudo machinactl db setup pod --migrate`: [database guide](guides/database.md).

### Sign in to the console

The web console at `https://<host>:5092` (the certificate is self-signed until you install your own) signs in with a **Linux account on that host, checked by PAM**. The generated `admin` password does **not** work there; it is for the controller API (`:5093`). The packages do not create a console user, so make one if you have none:

```bash
sudo useradd -m -s /bin/bash alice && sudo passwd alice
```

Open the URL, enter the username, continue, then enter the password (the login page has two steps). The shipped systemd unit runs `machina-daemon` as root, which is what lets PAM verify any local user's password; nothing else to configure. Until you create `/var/lib/machina/roles.json`, every PAM user is Admin. The controller-API login with the generated password, the role file and the details are in [INSTALL.md, Signing in](INSTALL.md#signing-in-console-and-controller-api).

**First start.** The controller refuses to start on the dev JWT secret or the password `admin` unless `MACHINA_ALLOW_DEV_SECRETS=1` is set; package installs generate real values, so you meet this only on hand-built setups.

## 2. Let nodes join (once)

Nodes join over HTTPS and pin the controller by its CA fingerprint, so the controller needs a join listener and something for new nodes to install:

```bash
sudo tee -a /etc/default/machina-platform >/dev/null <<'EOF2'
MACHINA_PUBLIC_URL=http://<controller-address>:5093
MACHINA_CONTROLLER_TLS_ADDR=0.0.0.0:5094
MACHINA_CONTROLLER_TLS_SANS=<controller-address>
EOF2
sudo machinactl dist publish                    # puts the agent where /dist serves it (checksummed)
sudo systemctl restart machina-controller
```

Allow port 5094 from your nodes only. The listener serves just join, the CA, health and the install script; the rest of the API stays on `127.0.0.1:5093`.

## 3. Add a node: one command or one click

- **Web:** Platform → Hosts → **Add machine** (or `/platform/enroll`). Press **Create token**; the page shows the one command (with a countdown and a lifetime choice), the Ansible / cloud-init / Terraform equivalents on the Automation tab, and a live map and terminal of the node joining. When validation fails it names the failing check and its fix and offers **Re-check**. If the controller's HTTPS join listener is off, a banner says so and names `MACHINA_CONTROLLER_TLS_ADDR`.
- **Command line, from the controller:** `sudo machinactl host add user@node` (needs SSH and sudo on the node).
- **Paste:** run the command the wizard shows (it carries a single-use token that expires in 1 hour) on the node as a normal user with sudo.

On a bare Ubuntu or Fedora node the command installs libvirt and QEMU, downloads the agent from your controller (checksums verified), checks the controller's CA fingerprint, receives the node's own certificate and token, starts the agent and waits to be validated. Nothing is copied by hand and no fleet-wide secret is sent.

```bash
sudo machinactl host list                       # NAME ADDRESS STATE VMS CPU% VALIDATION
```

Automating many nodes: [`deploy/`](../deploy/README.md) has an Ansible playbook, a cloud-init template, Terraform/OpenTofu and a Compose demo that all use the same command.

## 4. First VM

Web: **Create VM** (`/create`, or Platform → VM Builder). Pick a host (or let the scheduler choose), an image and a size. The guide for each screen: [customer/getting-started.md](customer/getting-started.md).

## 5. Day 2

```bash
sudo machinactl backup all                      # one verified archive: database, config, secrets, CAs (keep it private)
sudo machinactl restore /var/backups/machina/full/machina-full-<time>.tar.gz
sudo machinactl host drain NODE                 # move VMs off before maintenance (undrain to schedule again)
sudo machinactl host remove NODE                # its token and certificate stop working
```

**Upgrade:** take a backup, install the new packages on the controller, then on each node (controller first): `sudo apt install ./machina*_new.deb`. Configuration and data are kept. On a controller host, `sudo machinactl upgrade --from DIR` (a release directory) does the same in order: it takes `backup all` first, upgrades the controller, then the daemon, then the local agent, checks health after each step and rolls a failed step back by itself. `--dry-run` shows the plan first (see [INSTALL.md](INSTALL.md)).

## When something is wrong

| Symptom | Do |
|---|---|
| A machine will not install or join | `sudo machina-preflight --role agent --controller https://<controller>:5094` (add `--fix` to install libvirt/QEMU) |
| A host shows failed validation | Platform → Hosts → the host: each failed check says how to fix it |
| "failed tasks" on Overview | Platform → Tasks: grouped by cause, with a suggested fix |
| Forgot the generated `admin` (controller API) password | `sudo machinactl show-login` |
| Console rejects `admin` | Expected: use a Linux account ([above](#sign-in-to-the-console)) |

## Build from source (single host)

For a Linux host with KVM when you have no packages: Debian/Ubuntu or Fedora/RHEL-family (Rocky, Alma), booted with systemd, with `git` and a user who can use `sudo`.

```bash
git clone https://github.com/zyvorai/zyvor-machina.git machina && cd machina
./machinactl deploy
```

Run it as that user, not as root: packages are installed through `sudo`, the build runs as you. Allow about 8 GB of free disk for packages, toolchains and the first release build.

**What `deps` (run first by `deploy`) sets up.** All of it is skipped when already present, so re-running is safe.

- **System packages** from the distribution: libvirt (and headers), QEMU/KVM, compilers, `pkg-config`, OpenSSL and PAM headers, `libclang`, `protoc` and a few utilities. On the RHEL family it enables the CRB (or PowerTools / CodeReady Builder) repository.
- **Node.js for the web UI**: if no `node` 22.22 or newer (with npm) is found, a pinned Node 22 from nodejs.org, verified against a SHA-256 recorded in the source, is unpacked into `/usr/local/lib/machina-node`. The distribution's `node` is left alone.
- **Rust for your user**: a pinned toolchain through rustup. If you have no rustup, a pinned `rustup-init` (SHA-256 verified) installs it in your home; if you do, only the pinned toolchain is added and your default is unchanged.
- **guestkit**: the controller has a path dependency on `../../guestkit`, so the commit CI pins is cloned as `guestkit` next to the source directory. An existing checkout at another commit is never modified: `deps` stops and prints the command to run (`MACHINA_GUESTKIT_ANY=1` builds against it anyway).

Without `sudo` for the build part: `./machinactl toolchain` sets up Rust and guestkit for the current user, and `./machinactl build` checks every prerequisite first and names what is missing. The exact pins are in [`scripts/lib/build-prereqs.sh`](../scripts/lib/build-prereqs.sh). Behind a proxy, set `https_proxy`; `machinactl` carries it through `sudo`.

The native eBPF datapath is not built by this path: it needs a nightly toolchain and `bpf-linker` (`make bpf-deps`). Without them `machina-bpfd` is not installed and the rest of Machina works; run `make bpf-deps`, then `./machinactl build` and `sudo ./machinactl install` to add it.

**What `./machinactl deploy` does and installs.** It runs `deps`, builds the workspace in release mode **including the web UI** (it fails if Node/npm is missing), runs `make install`, creates a self-signed certificate in `/etc/machina/ssl` if the config uses the default paths and none exists, enables the daemon at boot and starts it. `./machinactl deploy --no-web` is the API-only opt-out:

- binaries in `/usr/local/bin` (`machina-daemon`, `machinactl`, `machina-cni` if built, and `machina-bpfd` if built with its eBPF programs); config `/etc/machina/config.toml` and `/etc/machina/backup.conf` (written on first install only, never overwritten); `/etc/default/machina-daemon`; the backup script and `machina-backup` units (timer not enabled: `machinactl backup enable`); systemd units in `/usr/lib/systemd/system`; state in `/var/lib/machina`.
- the web UI in `/usr/local/share/machina/web` (not with `--no-web`).
- **not** the controller or agent (`make install` copies them only with `INSTALL_PLATFORM=1`; `scripts/install-platform.sh` sets them up) and no generated `admin` password: that comes from the packages and `install-platform.sh`.

Console sign-in is a Linux (PAM) account as described above. It uses the PAM service named by `pam_service` in `/etc/machina/config.toml` (`sshd` by default, so a host without `openssh-server` needs it installed or another service set; `verify` warns about this). On the RHEL family and Fedora, `sudo` does not search `/usr/local/bin`: use `sudo /usr/local/bin/machinactl ...`.

## What was tested

[claims.md](claims.md) lists what has actually been run (the one-command join, the automation files) and what has not. The automation files are syntax-checked but most are not run end to end yet.
