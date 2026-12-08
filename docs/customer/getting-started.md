# Getting Started with Machina

## What you need

| | |
|---|---|
| A Machina host | Linux with KVM and libvirt, already installed ([install guide](../INSTALL.md)) |
| Its address | `https://<host>:5092` |
| A sign-in | A Linux account on that host, or your LDAP or single sign-on account if configured |
| A browser | A current Chrome, Edge, Firefox or Safari |

## 1. Open Machina

Go to `https://<host>:5092`. A new install uses a self-signed certificate, so your browser warns you once. Install your
organisation's certificate for production use.

To check that the server is up:

```bash
curl -sk https://<host>:5092/api/v1/health
```

## 2. Sign in

Enter your username, continue, then enter your password.

- **Linux account (the default).** Create one if you have none: `sudo useradd -m alice && sudo passwd alice`.
- **The generated `admin` password does not work here.** `sudo machinactl show-login` prints it for the controller API on
  port 5093 only.
- **LDAP or single sign-on** work when your administrator has set them up.

There are three roles: Admin, Operator and ReadOnly. **Until `roles.json` is configured, every account is an Admin.**
Configure it before production use ([sign-in details](../INSTALL.md#signing-in-console-and-controller-api)).

## 3. Find your way around

On a fleet install you land on **Overview**: one card for each host, with its VMs, and anything that needs attention. A
single-host install without the controller shows that host's dashboard instead.

- **Top bar:** Virtual Machines, then the Workloads, Infra, Ops, Secure and Admin menus.
- **Search:** press `⌘K` (or click the magnifier) to jump to any page, VM or action.
- **New VM:** the blue button in the top bar.
- **Settings → Appearance:** light or dark theme, and how much detail pages show (Normal, Power User or Advanced).

On a narrow screen the menus move behind a menu button.

## 4. Do something

| To | Go to |
|---|---|
| Create a VM | **New VM** |
| Open a VM's console | **Virtual Machines** → the VM → Console |
| Check a host | **Infra** → Hosts |
| Launch a self-service instance | **More** → Fleet Cloud |
| Run local containers | **Workloads** → Containers (needs Podman or Docker) |

## Next

- [Using the Dashboard](using-the-dashboard.md)
- [Common workflows](workflows.md)
- [Admin basics](admin-basics.md)
- [Page-by-page guides](pages/README.md)
