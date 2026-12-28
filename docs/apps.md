# Apps: containers across hosts

An app is a container image and the number of copies you want running. The controller places the copies on your
hosts, starts them again when they stop, and moves them when a host goes silent.

This is the first phase. Copies cannot yet reach each other by name, and nothing is published on the network.

## Before you start

On every host that should run apps:

- `machina-agent` of this version, joined to the controller.
- Podman with its system socket: `sudo systemctl enable --now podman.socket`.

A host without a container engine takes no apps.

## Run one

```yaml
app: web
project: shop
image: docker.io/library/nginx:alpine
replicas: 3
resources: { cpu: 0.5, memory: 256Mi }
env: { MODE: production }
```

```bash
machinactl app apply -f web.yaml
machinactl app get                       # all apps
machinactl app get web --project shop    # one app and its copies
machinactl app delete web --project shop
```

Sign in as for other fleet commands (`MACHINA_API_TOKEN`, or `MACHINA_USER` and `MACHINA_PASS`). The REST routes are
`GET /api/v1/apps`, `POST /api/v1/apps/apply` (the file as the body), and `GET` or `DELETE
/api/v1/apps/{project}/{name}` on the controller. Changing apps needs the operator role.

| Field | Meaning |
|---|---|
| `app` | Name: up to 40 lower-case letters, digits and hyphens |
| `project` | Defaults to `default` |
| `image` | Use a full reference; short names depend on each host's Podman settings |
| `replicas` | 0 to 50, default 1 |
| `resources.cpu` | Cores (`0.5`) or millicores (`500m`); reserved, and enforced as the limit |
| `resources.memory` | `Mi` or `Gi`; reserved, and enforced as the limit, without swap |
| `command` | Replaces the image's default command |
| `env` | Plain environment variables. They are stored unencrypted: do not put secrets here |
| `ports` | Recorded only; nothing is published |

Any other field is refused.

## What the controller does

- **Placement.** A copy goes to the answering host with the fewest copies of that app, then the most free memory.
  Free means total minus 256 MiB, minus the larger of what the host reports as used and what VMs and apps have asked
  for. A VM's vCPU counts as a quarter of a core. VM placement counts app reservations too.
- **Restarts.** Podman restarts a failing container up to five times. After that the controller starts it again, with
  pauses that double up to five minutes.
- **Silent hosts.** After 60 seconds without an answer, the host's copies are started elsewhere. If no host answers,
  nothing moves. When the host returns, its old containers are removed.
- **New versions.** Changing anything but `replicas` replaces running copies one at a time, waiting until all copies
  run before the next. A new version that does not start therefore stops the replacement. There are no health checks or
  automatic rollback yet: apply the old file again.
- **Controller down.** Running containers keep running. Nothing is placed or moved.

The controller only removes containers it created itself, marked with `machina.app.copy` and its own
`machina.app.owner`. Restoring an older controller database removes containers of apps that database does not know.

## Not yet

- A host that is cut off from the controller keeps running its copies while new ones start elsewhere. Do not use apps
  for anything that must never run twice.
- DRS and HA recovery of VMs do not count app reservations.
- Project quotas do not count apps.
- Maintenance mode stops new copies arriving but does not move the ones already there.
