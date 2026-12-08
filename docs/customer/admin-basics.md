# Admin Basics

## Ports

| Port | Service | Who needs to reach it |
|------|---------|-----------------------|
| 5092 | `machina-daemon`: web console, API, WebSockets (HTTPS) | Users |
| 5093 | `machina-controller` (fleet installs) | The host itself; the daemon forwards to it |
| 50051 | `machina-agent` on each managed host | The controller |

The full list is in the [handbook](../handbook/README.md#ports).

## Before production

- **Roles.** Configure `roles.json`. Without it every account that can sign in is an Admin.
- **Certificate.** Replace the self-signed certificate.
- **Secrets.** Set a strong `MACHINA_JWT_SECRET`.
- **Never** set `MACHINA_DAEMON_SKIP_AUTH` or `MACHINA_SKIP_AUTH` outside a lab.
- **Backups.** Back up the controller (`sudo machinactl backup all`) and test a restore.
- **Alerts.** Add a notification channel, or alerts reach no one.

See also [customer site readiness](../CUSTOMER_SITE_READINESS.md).

## Sign-in methods

Linux accounts (PAM) work by default. LDAP, OIDC and SAML can be added:
[admin configuration](../handbook/admin-configuration.md).

## Installing and checking

Build and install with `./machinactl deploy`, then check with `./machinactl status` and `./machinactl health`.
Details: [install guide](../INSTALL.md).

## Containers

Podman or Docker on the host is optional and used if found:

```toml
[vessel]
enabled = true
# socket = "/run/podman/podman.sock"
auto_discover = true
```

If the engine is down, Machina still starts. Fix the socket, then reconnect from **Workloads** → Containers.

## Related

- [Getting Started](getting-started.md)
- [Admin configuration](../handbook/admin-configuration.md)
