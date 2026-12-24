# Install Machina

Three ways in. Pick by what you have.

| You have | Use |
|---|---|
| A Linux host and a clone of this repository | [Source install](#source-install-single-host): `./machinactl deploy` |
| The release tarball (works offline) | [Release tarball](#release-tarball): `sudo ./install.sh --all` |
| `.deb` / `.rpm` files you built yourself | [Packages](#packages-you-build) |

The release page, <https://github.com/zyvorai/zyvor-machina/releases>, carries one tarball per architecture
(`machina-<version>-linux-amd64.tar.gz` and `-arm64`) with the binaries, web UI, systemd units and an installer,
plus `SHA256SUMS-<arch>` and a CycloneDX SBOM. The release workflow builds the tarball only
(`scripts/release/build-release.sh --bundle-only`); `.deb` and `.rpm` files come from running that script yourself.

## Requirements

- 64-bit Linux (x86_64 or aarch64) with hardware virtualisation, so that `/dev/kvm` exists, plus libvirt and QEMU.
- `machinactl deps` installs build and runtime packages on the Debian/Ubuntu and Fedora/RHEL families (Rocky, Alma). On
  other distributions install the packages yourself.
- For the eBPF datapath: a kernel with BTF and cgroup v2. `GET /api/v1/bpf/status` reports what your kernel supports.
- Any current browser. Consoles need no plugins.

Check a machine before installing:

```bash
sudo machinactl preflight                          # hardware virtualisation, /dev/kvm, libvirt, ports, disk, memory, clock
sudo machinactl preflight --role agent --controller https://<controller>:5093
```

`--role agent|controller|daemon` checks only what that role needs, `--json` is for scripts, `--fix` offers to install
missing libvirt and QEMU. On a cloud instance, `machinactl cloud check` names the provider and says what to do when
KVM is missing (nested virtualization or a bare-metal instance type).

### Ports

| Port | Service | Notes |
|---|---|---|
| 5092 | `machina-daemon` | Web console and REST API, HTTPS by default |
| 5093 | `machina-controller` | Fleet API; plain HTTP on loopback by default, reached through the daemon's proxy |
| 5094 | controller join listener | HTTPS, off until you set `MACHINA_CONTROLLER_TLS_ADDR`; serves only join, the CA, health and the install script |
| 50051, 50052 | `machina-agent` | gRPC (50051) and console proxy (50052) on every compute node |

## What the components are

| Component | What it does | Put it on |
|---|---|---|
| `machina-daemon` | Single-host API, sign-in, console proxies, web UI | Every host you want to manage directly |
| `machina-controller` | Fleet control plane: hosts, HA, scheduling, Fleet Cloud | One management host |
| `machina-agent` | Per-host gRPC agent | Every compute node of a fleet |
| `machina-bpfd` | Root eBPF datapath | Every host that should get it |

The daemon alone is a complete single-host manager. A fleet is one controller plus an agent on each compute node.

## Source install (single host)

On a Linux host with systemd and `git`, as your own user (who can use `sudo`):

```bash
git clone https://github.com/zyvorai/zyvor-machina.git machina && cd machina
./machinactl deploy        # deps, build (including the web UI), install, start, verify
```

`deploy` runs `machinactl deps` (system packages including `protoc`, Node.js for the web build, the pinned Rust toolchain
for your user and the pinned [`guestkit`](https://github.com/zyvorai/zyvor-guestkit) checkout as `../guestkit`), builds
as your user, installs the daemon and web console under `/usr/local` and `/etc/machina`, enables and starts
`machina-daemon` and runs a verification. It makes a self-signed TLS certificate. The first build takes a while and needs
several GB of free disk; re-running is safe. `./machinactl deploy --no-web` installs the API only.

`deploy` installs the daemon only. For a controller and agent on the same machine use the tarball or packages below,
`scripts/install-platform.sh` (controller and agent from a source tree; `--help` lists its options), or
`./scripts/deploy-remote.sh user@host --platform` from another machine (see below).

Other `machinactl` commands you will use afterwards: `status`, `logs`, `restart`, `health`, `doctor`, `reinstall`
(rebuild, reinstall, verify), `upgrade`, `uninstall`. `./machinactl help` lists everything and `./machinactl help <command>`
shows examples.

### Deploying to a remote host from your laptop

Sources are rsync'd to the server and built there; nothing compiles locally.

```bash
./scripts/deploy-remote.sh user@host                  # build and install the daemon and web UI on the server
./scripts/deploy-remote.sh user@host --platform       # plus controller and agent
./scripts/deploy-remote.sh user@host --remote-build   # compile only, no install
```

## Release tarball

Download the tarball for your architecture and its `SHA256SUMS-<arch>`, verify, unpack, install:

```bash
sha256sum -c SHA256SUMS-amd64 --ignore-missing     # or SHA256SUMS-arm64
tar xzf machina-*-linux-amd64.tar.gz && cd machina-*-linux-amd64
sudo ./install.sh --all            # or any of --daemon / --controller / --agent
```

The installer needs libvirt and QEMU to be present already. It never installs operating-system packages and says exactly
what is missing. It installs under `/usr/local`, creates first-run secrets and starts the services.

| Flag | Effect |
|---|---|
| `--all`, `--daemon`, `--controller`, `--agent` | Which components to install |
| `--bind ADDR` | Make the web UI listen on this address (`0.0.0.0` for all interfaces) |
| `--no-start` | Install without starting services |
| `--join URL --token T` or `--token-file F` | Install the agent and join a controller in one step |
| `--no-expose` | Used with `--join`: keep the agent on loopback |
| `--uninstall`, `--purge` | Remove (data is kept unless `--purge`) |

After installing a controller, print the sign-in details:

```bash
sudo machinactl show-login     # URL, user `admin` and the generated password
```

## Packages you build

```bash
scripts/release/build-release.sh --version 1.2.0 --bin-dir target/release --web-dir web/dist
sudo apt install ./machina_*_amd64.deb ./machina-controller_*_amd64.deb ./machina-agent_*_amd64.deb   # Debian, Ubuntu
sudo dnf install ./machina-*.rpm                                                                       # Fedora, RHEL family
```

This needs `nfpm` and Rust binaries you built on Linux. The first install generates `/etc/default/machina-platform`
(controller JWT secret, controller-to-agent token and bootstrap admin password; mode 0600) and starts the services. Set
`MACHINA_NO_START=1` before installing to skip starting them.

## Sign in

There are two separate logins on an install that includes the controller.

**Web console (`https://<host>:5092`): a Linux account on that host, checked by PAM.** The daemon verifies the user name
and password through the PAM service named by `[auth].pam_service` in `/etc/machina/config.toml` (default `sshd`). The
generated `admin` user is not a Linux account, so create or choose one:

```bash
sudo useradd -m -s /bin/bash alice && sudo passwd alice
```

Open the console, enter the user name, continue, then enter the password (two steps). An account that the PAM stack would
refuse for password login is refused here too. The shipped systemd unit runs `machina-daemon` as root, which is what lets
PAM verify other users' passwords. LDAP, OIDC and SAML are optional alternatives; see
[configuration](reference/configuration.md#auth).

If `/var/lib/machina/roles.json` is missing or empty, every PAM user is an Admin. Once it has entries, users who are not
listed are read-only. Fill it in before you give the URL to anyone.

**Controller API (`http://127.0.0.1:5093`): the generated `admin` password.** `MACHINA_ADMIN_PASSWORD` in
`/etc/default/machina-platform` is the controller's own account. `machinactl host ...` and the daemon's proxy to the
controller use it. It does not sign in to the console.

```bash
PW=$(sudo sed -n 's/^password: //p' /etc/machina/INITIAL_ADMIN_PASSWORD)
TOKEN=$(curl -s -X POST http://127.0.0.1:5093/api/v1/auth/login -H 'Content-Type: application/json' \
        -d "{\"username\":\"admin\",\"password\":\"$PW\"}" | jq -r .token)
curl -s -H "Authorization: Bearer $TOKEN" http://127.0.0.1:5093/api/v1/hosts
```

Treat `/etc/machina/INITIAL_ADMIN_PASSWORD` and `/etc/default/machina-platform` as secrets.

### Development flags

The controller refuses to start with the built-in development JWT secret or with the admin password `admin` unless
`MACHINA_ALLOW_DEV_SECRETS=1` (or `MACHINA_SKIP_AUTH=1`) is set. Package and tarball installs generate real values, so you
only meet this on a hand-built setup. `MACHINA_DAEMON_SKIP_AUTH=1` (in `/etc/default/machina-daemon`) makes the daemon's
API routes accept every request as an admin. Never set either on a reachable host.

## Let nodes join a fleet

On the controller, turn on the join listener, publish the agent and restart:

```bash
sudo machinactl bootstrap --public-url https://<controller>:5093 --tls-addr 0.0.0.0:5094
```

`bootstrap` sets `MACHINA_PUBLIC_URL` and the join listener in `/etc/default/machina-platform` (mode 0600), restarts the
controller if they changed, publishes the agent and waits for health. Run it once. Allow port 5094 from your nodes only.
The manual equivalent is to set `MACHINA_PUBLIC_URL`, `MACHINA_CONTROLLER_TLS_ADDR` and `MACHINA_CONTROLLER_TLS_SANS`
in that file, run `sudo machinactl dist publish` and restart `machina-controller`.

Adding the nodes themselves is in the [tutorial](tutorial.md#add-a-host-to-a-fleet).

## Database

The controller keeps its state in embedded SQLite by default. For a large fleet or several controllers, use PostgreSQL:

```bash
sudo machinactl db setup pod --migrate     # managed PostgreSQL 16 in Podman, copies your SQLite data
sudo machinactl db status                  # backend, login, size, migrations
sudo machinactl db backup                  # pg_dump, or an online copy on SQLite
```

`machinactl db setup` also takes `package`, `external` and `sqlite` (the way back; the SQLite file is never touched).
`machinactl db` hands over to `scripts/db/machina-db.sh`. At install time, `scripts/install-platform.sh --database
pod|package|external|sqlite` makes the same choice.

## Upgrade

Packages: `apt install ./new.deb` or `dnf upgrade ./new.rpm`. Configuration and data are kept and services restart. Tarball:
run the new `install.sh` again. Upgrade the controller before the agents.

From a release directory or a source checkout, in one guarded step:

```bash
sudo machinactl upgrade --from DIR --dry-run   # what would change, version-skew check, nothing touched
sudo machinactl upgrade --from DIR             # DIR holds machina-controller, machina-daemon, machina-agent, machina-bpfd
sudo machinactl upgrade --pull                 # in a git checkout: git pull, build, then upgrade
```

`upgrade` takes `machinactl backup all` first, then upgrades the controller, the daemon and the agent in that order. Each
step swaps the binary (the old one stays as `<binary>.prev`), restarts the service and waits (`--health-wait`, default 60
seconds) for it to be healthy. An unhealthy step is rolled back at once and the command exits 1. Other flags:
`--no-backup`, `--no-agent`, `--allow-downgrade`. Remote agents are not touched: upgrade them after the controller.

## Back up and restore the controller

```bash
sudo machinactl backup all                     # one archive in /var/backups/machina/full/ (--out DIR, --keep N)
sudo machinactl restore /var/backups/machina/full/machina-full-<time>.tar.gz
```

The archive holds the database, `/etc/default/machina-*`, `/etc/machina` and the fleet certificate authorities, with a
checksum manifest. It contains secrets: keep it private. `restore` verifies the checksums, keeps the current files under
`/var/lib/machina/pre-restore-<time>/`, restores, restarts the controller and daemon and checks health (`--yes` skips the
question). Take a backup before every upgrade. VM backups are separate; see the [tutorial](tutorial.md#back-up-a-vm).

## Uninstall

- Source install: `sudo ./machinactl uninstall`. State is kept in `/var/lib/machina`; remove it by hand to delete the data.
- Tarball: `sudo ./install.sh --uninstall` (add `--purge` to remove data).
- Packages: `apt remove machina machina-controller machina-agent` or `dnf remove ...` keeps your data. `apt purge`, or
  deleting `/etc/machina`, `/etc/default/machina-*` and `/var/lib/machina`, removes it.
