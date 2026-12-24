# Configuration reference

This page lists the settings that `machina-daemon` reads from its TOML file. It is written from
`core/src/config.rs` (the struct definitions and their defaults) and `contrib/machina.toml` (the shipped example, which
the installer copies to `/etc/machina/config.toml`). Every key is optional: a missing key takes the default shown.

## Where the file lives

`machina-daemon` loads the first file that exists, in this order:

1. `/etc/machina/config.toml`
2. `~/.machina/config.toml`

A file that fails to parse is skipped with a warning in the log; with no usable file the built-in defaults apply. The
shipped systemd unit also passes `--config /etc/machina/config.toml`. Command-line flags override the file:

| Flag | Meaning |
|---|---|
| `--host ADDR` | Address to bind (`[daemon].host`) |
| `-p`, `--port N` | Port to bind (`[daemon].port`) |
| `--libvirt-uri URI` | libvirt connection (`[libvirt].uri`) |
| `-c`, `--config PATH` | Config file path |

`examples/config.toml` is a second, longer annotated example.

**Built-in defaults versus the shipped file.** With no config file at all, TLS is off (`[tls].enabled` defaults to
`false`) and the daemon serves plain HTTP. The file the installer writes turns TLS on with a self-signed certificate.
`enabled = true` is not enough on its own: if `cert_path` or `key_path` is empty the daemon falls back to plain HTTP.

## Environment files

Services read environment files named in their systemd units:

| File | Read by | Typical contents |
|---|---|---|
| `/etc/default/machina-daemon` | daemon | `RUST_LOG`, `MACHINA_PLATFORM_CONTROLLER_URL`, `MACHINA_PLATFORM_AUTH`, `MACHINA_DAEMON_SKIP_AUTH` (development only). See `contrib/machina-daemon.default` |
| `/etc/default/machina-platform` | controller, agent, and the daemon | `MACHINA_JWT_SECRET`, `MACHINA_ADMIN_PASSWORD`, `MACHINA_AGENT_TOKEN`, `MACHINA_PUBLIC_URL`, `MACHINA_CONTROLLER_TLS_ADDR`, `MACHINA_CONTROLLER_TLS_SANS`, `MACHINA_CONTROLLER_ID`, `MACHINA_AGENT_ADDR`, `MACHINA_LIBVIRT_URI`, `MACHINA_WEB_URL`. See `contrib/machina-platform.env` |
| `/etc/machina/backup.conf` | backup timer | `api_url`, `backup_dir`, `nfs_target`, retention. See `contrib/backup.conf` |

Keep `/etc/default/machina-platform` at mode 0600: it holds secrets.

## `[general]`

| Key | Default | Meaning |
|---|---|---|
| `refresh_interval_secs` | `5` | Refresh interval |
| `default_project_tag` | empty | VM tag prefix for multi-project hosts, e.g. `project:` |

## `[daemon]`

| Key | Default | Meaning |
|---|---|---|
| `host` | `"0.0.0.0"` | Bind address |
| `port` | `5092` | Bind port |

## `[tls]`

| Key | Default | Meaning |
|---|---|---|
| `enabled` | `false` (the shipped file sets `true`) | Serve HTTPS |
| `cert_path` | empty (shipped: `/etc/machina/ssl/cert.pem`) | Certificate |
| `key_path` | empty (shipped: `/etc/machina/ssl/key.pem`) | Private key |

`sudo machinactl tls` generates a self-signed certificate in `/etc/machina/ssl/`.

## `[libvirt]`

| Key | Default | Meaning |
|---|---|---|
| `uri` | `"qemu:///system"` | libvirt connection URI |
| `create_backend` | `"virt_install"` | VM create engine when a request does not set one: `virt_install` or `libvirt_xml` |
| `dual_connection` | `false` | Connect to both `qemu:///system` and `qemu:///session`; ignores `uri` when true |
| `extra_uris` | `[]` | More read-only libvirt URIs (e.g. `qemu+ssh://other-host/system`) merged into VM lists |
| `guest_agent_by_default` | `true` | Install the GuestKit agent on every new VM |
| `guestkit_agent_binary` | `"/usr/local/bin/guestkitd"` | Host path of the `guestkit` binary used for the cloud-init seed and offline inject |
| `iso_upload_dir` | `"/var/lib/libvirt/images/isos"` | The only directory browser ISO uploads are written to |
| `iso_upload_max_gib` | `16` | Largest accepted ISO upload; `0` turns uploads off |
| `mkosi_allowed` | `true` | Allow mkosi image builds through `mkosi_workspace` in a create request (needs `mkosi` on the host) |
| `virt_builder_allowed` | `false` | Legacy libguestfs `virt-builder` fields on create requests |
| `virt_builder_default_ssh_pubkey_path` | empty | Public key injected when a request sends none |
| `virt_builder_update` | `true` | Pass `--update` to `virt-builder` |
| `virt_builder_default_packages` | `[]` | Packages always installed by `virt-builder` |
| `virt_image_build_max_concurrent` | `2` | Concurrent async image-build jobs |
| `virt_image_build_timeout_secs` | `0` | Wall-clock limit per build; `0` is unlimited |
| `virt_image_build_min_free_parent_bytes` | `536870912` | Minimum free space where the image is written (512 MiB) |
| `virt_image_build_min_free_tmp_bytes` | `268435456` | Minimum free space in `TMPDIR` (256 MiB) |
| `dockur_windows_allowed` | `false` | Allow Windows golden-image builds through dockur (Podman and KVM) |
| `dockur_disk_size`, `dockur_ram_size`, `dockur_cpu_cores` | empty | Override the dockur `DISK_SIZE`, `RAM_SIZE`, `CPU_CORES` |

## `[backup]`

| Key | Default | Meaning |
|---|---|---|
| `backup_dir` | `"/var/lib/machina/backups"` | Local backup directory |
| `nfs_target` | empty | NFS share, e.g. `192.168.1.100:/backups/machina`; used instead of `backup_dir` when set |
| `with_disks` | `false` | Include disk images, not just VM definitions |
| `retain` | `7` | Backups kept |

## `[auth]`

| Key | Default | Meaning |
|---|---|---|
| `pam_service` | `"sshd"` | PAM service (a file in `/etc/pam.d/`) used for console and API sign-in. `sshd` follows the same rules as SSH password login; `login` is aimed at TTYs and often blocks root over the web |
| `max_sessions_per_user` | `0` | Concurrent browser sessions per user; `0` is unlimited |
| `max_sessions_global` | `1000` | Browser sessions in memory; the oldest is evicted past this |

### `[auth.oidc]`

OpenID Connect sign-in in addition to PAM.

| Key | Default | Meaning |
|---|---|---|
| `enabled` | `false` | Turn OIDC on |
| `issuer_url`, `client_id`, `client_secret` | empty | Your identity provider's values |
| `redirect_url` | empty | Callback served by Machina, e.g. `https://host:5092/api/v1/auth/oidc/callback` |
| `scopes` | `["openid", "profile", "email"]` | Must include `openid` |
| `username_claim` | `"preferred_username"` | Claim used as the session user name |
| `groups_claim` | `"groups"` | Claim holding group membership |
| `linux_username_claim` | `"preferred_username"` | Claim mapped to a local Linux user for sudo-gated host operations |
| `admin_groups`, `operator_groups` | `[]` | Groups mapped to the admin and operator roles |
| `default_role` | `"read_only"` | Role when no group matches: `admin`, `operator` or `read_only` |
| `button_label` | `"Sign in with SSO"` | Login button text |
| `require_local_user_for_session_libvirt` | `false` | Require a mapped local user for `qemu:///session` VM creation |

### `[auth.ldap]`

LDAP or Active Directory password sign-in, tried before PAM when enabled.

| Key | Default | Meaning |
|---|---|---|
| `enabled` | `false` | Turn LDAP on |
| `url` | empty | `ldap://host:389` or `ldaps://host:636` |
| `base_dn` | empty | Base DN for the user search |
| `user_filter` | `"(uid={username})"` | Search filter with a `{username}` placeholder |
| `bind_dn`, `bind_password` | empty | Optional service account for the search; empty means a direct bind with `user_dn_template` |
| `user_dn_template` | empty | e.g. `uid={username},ou=people,dc=example,dc=com` |
| `username_attribute` | `"uid"` | Attribute used as the session user name |
| `use_tls`, `insecure_tls` | `false` | TLS options |
| `member_attribute` | `"memberOf"` | Group-membership attribute |
| `admin_group_substrings`, `operator_group_substrings`, `readonly_group_substrings` | `[]` | A group DN or name containing one of these maps to that role |

### `[auth.saml]`

The SAML settings (`enabled`, `sp_entity_id`, `sp_acs_url`, `idp_entity_id`, `idp_metadata_url`, `idp_metadata_xml`,
`name_id_format`, `button_label`, `admin_groups`, `operator_groups`, `default_role`, `notes`) are read from the file, but
the source marks them as configuration only until SAML login is implemented. Do not rely on them.

### `[auth.run_as_user]`

Off by default; see `contrib/run-as-user/README.md`. Keys: `enabled` (`false`), `mode` (`disabled`,
`sudo`, `polkit` or `setuid_helper`), `setuid_helper_path` (`/usr/local/libexec/machina-run-as-user`),
`prefer_session_libvirt_on_impersonation` (`false`).

## `[ssh_terminal]`

Browser SSH terminal.

| Key | Default | Meaning |
|---|---|---|
| `session_ttl_secs` | `120` | How long a created session id stays valid (clamped to 30 to 3600) |
| `allow_adhoc_hosts` | `true` | Accept a `host` in the request when no `target_id` is sent |
| `legacy_plain_host_websocket` | `false` | Legacy `/ws/v1/ssh/{host}` WebSocket without a session; keep off |

Pre-approved targets are an array of tables:

```toml
[[ssh_terminal.targets]]
id = "lab-db"
host = "10.0.0.20"
ssh_user = "root"
```

## `[fleet]`

Optional multi-daemon view (aggregate health and VM lists, proxied lifecycle). This is separate from the controller-based
fleet in the [tutorial](../tutorial.md#add-a-host-to-a-fleet).

| Key | Default | Meaning |
|---|---|---|
| `enabled` | `false` | Turn it on |
| `primary_peer`, `standby_peer` | empty | Peer names |

Peers are `[[fleet.peers]]` tables with `name`, `url` (e.g. `https://hypervisor2:5092`), `api_token` and `insecure_tls`.

## History and audit

| Section | Key | Default | Meaning |
|---|---|---|---|
| `[metrics_history]` | `enabled` | `true` | In-memory ring of host and VM metric samples, served at `GET /api/v1/metrics/history` |
| | `interval_secs` | `30` | Seconds between samples (minimum 15) |
| | `max_points` | `120` | Samples kept in memory |
| | `persist` | `true` | Append samples to `/var/lib/machina/metrics-history.jsonl` |
| | `max_file_mb` | `32` | Trim the persisted file past this size |
| | `remote_write_url`, `remote_write_authorization` | empty | Remote-write target |
| `[inventory_history]` | `enabled` | `true` | Periodic hardware inventory in `/var/lib/machina/hardware-inventory.jsonl` |
| | `interval_secs` | `3600` | Seconds between snapshots (minimum 60) |
| | `max_file_mb` | `64` | Oldest lines are dropped past this size |
| `[k8s_inventory_history]` | `enabled` | `false` | Append Kubernetes inventory to `/var/lib/machina/k8s-cluster-inventory.jsonl` |
| | `max_file_mb` | `32` | |
| `[audit]` | `max_file_mb` | `64` | Rotate `/var/lib/machina/audit.log` past this size; `0` is no rotation |
| | `rotate_keep` | `5` | Rotated files kept |
| | `syslog_enabled` | `false` | Mirror events to syslog |
| | `http_webhook_url`, `webhook_authorization` | empty | POST each event as JSON to a URL |
| | `sign_lines` | `false` | Prefix each line with a `sha256:` digest; check with `machinactl audit verify` |

## `[observability]`

| Section | Key | Default | Meaning |
|---|---|---|---|
| `[observability.otlp]` | `enabled` | `false` | Export to an OTLP/HTTP collector |
| | `endpoint` | empty | Base URL, e.g. `http://127.0.0.1:4318`; `/v1/metrics` and `/v1/logs` are appended |
| | `interval_secs` | `60` | Export interval |
| | `export_metrics`, `export_logs`, `export_traces` | `true` | Signals to export |
| | `authorization` | empty | `Authorization` header value |
| `[observability.linux_audit]` | `enabled` | `true` | Read recent auditd events |
| | `max_events` | `200` | |
| | `health_avc_threshold` | `0` | Raise a health problem past this many AVC denials; `0` is off |

## Optional integrations

| Section | Key (default) | Meaning |
|---|---|---|
| `[vessel]` | `enabled` (`true`), `socket` (empty), `auto_discover` (`true`) | Local Podman or Docker engine; missing sockets are tolerated |
| `[kubevirt]` | `default_namespace` (`"default"`), `default_storage_class`, `datavolume_padding_gi` (`5`), `virtio_container_disk_image`, `machine_type` (`"q35"`), `exec_enabled` (`false`), `kubectl_binary`, `virtctl_binary`, `kubeconfig_path`, `upload_timeout_minutes` (`120`) | Defaults for `GET /api/v1/vms/{name}/kubevirt-bundle`. `exec_enabled` lets the daemon run `kubectl` and `virtctl` |
| `[fluxvm]` | `enabled` (`false`), `base_url` (`"http://127.0.0.1:7788"`), `token`, `token_file`, `insecure_tls` (`false`), `default_backend` (`"auto"`) | FluxVM backend next to libvirt; `default_backend` is one of `auto`, `qemu`, `cloud-hypervisor`, `firecracker`, `flux-vm` |
| `[guestkit]` | `enabled` (`false`), `base_url` (`"http://127.0.0.1:8080"`), `insecure_tls` (`false`) | GuestKit worker proxy under `/api/v1/guestkit/*` |

## Controller and agent

The controller and agent are configured through environment variables in `/etc/default/machina-platform`, not through
this TOML file. The variables that matter first are:

| Variable | Meaning |
|---|---|
| `MACHINA_JWT_SECRET` | Signing secret; use the same value on daemon, controller and agent. Without one the controller generates a random secret per process |
| `MACHINA_ADMIN_PASSWORD` | The controller's `admin` password |
| `MACHINA_AGENT_TOKEN` | Shared agent token for hosts that did not join with their own |
| `MACHINA_PUBLIC_URL` | URL nodes use to reach the controller |
| `MACHINA_CONTROLLER_TLS_ADDR`, `MACHINA_CONTROLLER_TLS_SANS` | Join listener address and its certificate names |
| `MACHINA_ALLOW_DEV_SECRETS`, `MACHINA_SKIP_AUTH` | Development only; see [install.md](../install.md#development-flags) |

`machinactl` itself reads `MACHINA_URL` (default `https://127.0.0.1:5092`) and `MACHINA_API_TOKEN`.
