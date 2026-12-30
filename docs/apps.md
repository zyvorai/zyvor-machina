# Apps: containers across hosts

An app is a container image and the number of copies you want running. The controller places the copies on your
hosts, starts them again when they stop, and moves them when a host goes silent.

> **Experimental.** Do not rely on it. The basics have been tried on one real host (see [Tried so far](#tried-so-far));
> the rest of this page describes what the code is written to do.

This is the first phase. Copies cannot yet reach each other by name, and nothing is published on the network.

## Before you start

The controller, the daemon you sign in to, `machinactl` and the agents all need to be of this version. On every host that
should run apps:

- `machina-agent`, joined to the controller.
- Podman with its system socket: `sudo systemctl enable --now podman.socket`. The agent also accepts a Docker socket, or
  one named by `CONTAINER_HOST` or `DOCKER_HOST`.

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

`apps` works as well as `app`. `apply -f -` reads standard input. `get NAME` and `delete NAME` look in the project
`default` unless you pass `--project`; `get` without a name lists every app you can see. `-o json` prints the raw reply.

Sign in as for other fleet commands (`MACHINA_API_TOKEN`, or `MACHINA_USER` and `MACHINA_PASS`). The commands go to the
controller through the daemon.

## Web console

**Container Apps** (under Compute, `/platform/apps`) lists the apps with wanted and running copies and their hosts,
shows each copy, applies an app file and deletes an app. It asks before a file replaces an existing app.

## REST API

On the controller (through the daemon: `/api/v1/platform/controller/api/v1/...`):

| Route | Does |
|---|---|
| `GET /api/v1/apps` | List the apps you can see, with their copies |
| `POST /api/v1/apps/apply` | Create or change an app; the body is the app file, YAML or JSON |
| `GET /api/v1/apps/{project}/{name}` | One app and its copies |
| `DELETE /api/v1/apps/{project}/{name}` | Remove the app and its containers |

Applying and deleting need the operator role. Project membership applies as it does for machines, and project-scoped API
keys cannot use these routes. Replies never include `env`, `command` or `ports`.

## The app file

| Field | Meaning |
|---|---|
| `app` | Required. 1 to 40 lower-case letters, digits and hyphens; no hyphen first or last |
| `project` | 1 to 64 characters without `/`, not blank, `.` or `..`; defaults to `default` |
| `image` | Required. Use a full reference; short names depend on each host's Podman settings. No tag means `latest` |
| `replicas` | 0 to 50, default 1 |
| `resources.cpu` | Required. Cores (`0.5`) or millicores (`500m`), 0.05 to 64 cores; reserved, and set as the limit |
| `resources.memory` | Required. Whole `Mi` or `Gi`, 16Mi to 1024Gi; reserved, and set as the limit, without swap |
| `command` | A list that replaces the image's default command |
| `env` | Plain environment variables. They are stored unencrypted: do not put secrets here |
| `ports` | Up to 16 port numbers. Recorded only; nothing is published |

Any other field is refused. Containers are started with `no-new-privileges`. A host pulls an image only when it does not
have it, so pushing a new image under the same tag changes nothing on such a host: use a new tag.

## Status

`status` on an app is empty once every wanted copy of the current version runs. Otherwise it is one of:

- `starting: 1 of 3 copies running`
- `updating: 2 of 3 copies on the new version`
- `waiting: no answering host has 0.5 CPU and 256Mi memory free`

The first two add `; last error: …` when a copy that is not running has reported one. A copy counted as on the new
version is running, but may not yet have run for 60 seconds.

## What the controller is written to do

The leading controller compares the hosts with the database every 5 seconds.

- **Placement.** Only hosts that answer and are online, schedulable and not in maintenance are considered, and only if
  both CPU and memory fit. A copy goes to the one with the fewest copies of that app, then the most free memory. Free
  memory is total minus 256 MiB, minus the larger of what the host reports as used and what running VMs and apps have
  asked for. Free CPU is the core count minus app reservations and a quarter of a core for each running VM's vCPU. If
  nothing fits, the app's status says it is waiting.
- **VM placement.** On hosts that have app copies, choosing a host for a new VM counts app memory and CPU
  reservations, with each vCPU again a quarter of a core. The core count comes from the agent; until a host has
  reported it, CPU is not counted there. Hosts without app copies are judged on measured load as before. Making room
  by preempting VMs considers memory only.
- **Restarts.** Podman restarts a failing container up to five times. The controller also starts any copy it finds
  neither running nor restarting, with pauses that double from 10 seconds up to five minutes. A copy that has run for
  ten minutes starts from the short pause again.
- **Failed starts.** After three failed starts in a row (the image cannot be pulled, the engine refuses the container,
  or the start takes over ten minutes) the copy is placed on another host that has room, and the failing host is passed
  over for that version for ten minutes. A move never goes back to such a host; a missing or new copy does only when no
  other host has room. With nowhere else to go, the copy keeps being retried where it is. A container that starts and
  then exits is not a failed start and is not moved.
- **Silent hosts.** After 60 seconds without an answer, the host's copies are started elsewhere. If no host answers,
  nothing moves. The 60 seconds start over when a controller takes the lead or restarts, after more than 30 seconds
  without looking at the hosts, and while no host answers. When the host returns, its old containers are removed.
- **New versions.** Changing anything but `replicas` replaces copies one at a time. Writing the same size another way
  (`0.5` or `500m`, `1Gi` or `1024Mi`) is not a change. An old copy that is not running is replaced first, in its own
  place. Otherwise, when there is room, the new copy is started beside the old ones and an old one is removed once the
  new one has been seen running for 60 seconds, so for that time the app has one copy more than asked. Without room, an
  old copy is removed first and its replacement takes its place, so an app with one replica is down meanwhile; a running
  copy is not removed this way while another old one is stopped. If no replacement would fit, nothing is removed and the
  status says it is waiting. The next step waits until every new copy has been running for 60 seconds and no host with a
  copy is silent, so a version that keeps crashing stops the replacement. The controller looks every 5 seconds: a
  container that Podman restarts between two looks, or that crashes after more than 60 seconds, is not noticed. While
  the new version is unproven, old copies that stop are started again as they were; a copy lost with a silent host is
  replaced by the new version.
- **Going back.** There are no health checks or automatic rollback yet: apply the old file again. Copies still built as
  that file asks are kept, and only the others are replaced.
- **Errors.** An app the controller cannot process, for instance because its stored file cannot be read, is skipped and
  logged; the other apps carry on.
- **Deleting.** Containers are removed at the next check, which can take about a minute when no apps are left.
- **Controller down.** Running containers keep running. Nothing is placed or moved.

The controller only removes containers it created itself, marked with `machina.app.copy` and its own
`machina.app.owner`. Restoring an older controller database removes containers of apps that database does not know.

## Tried so far

On 30 December 2026, with `nginx:alpine` on a single host running Podman, before `status` reported progress:

| Tried | Seen |
|---|---|
| One copy | Served HTTP 200, with its CPU and memory limits and `no-new-privileges` set |
| `podman kill`, `podman stop` | Running again within about a minute |
| Scale from 1 to 3 | All running in under 30 seconds |
| A new `env` value with 3 copies | All replaced, one at a time, in about 6.5 minutes |
| An image tag that does not exist | Old copies kept running; the new copy showed the pull error |
| Delete | All its containers removed |

Some starts failed with `netavark: create veth pair: Invalid argument` from Podman. Retries recovered those that were
waited for. The same host had shown this error before outside apps.

Not tried: more than one host (placement across hosts, moving off a silent host), `machinactl app` and the web page.

## Not yet

- Copies cannot reach each other by name, and nothing is published on the network.
- There are no volumes: what a container writes is lost when the copy is replaced.
- A host that is cut off from the controller keeps running its copies while new ones start elsewhere. Do not use apps
  for anything that must never run twice.
- DRS and HA recovery of VMs do not count app reservations.
- Project quotas do not count apps.
- Maintenance mode stops new copies arriving but does not move the ones already there.
