# API

Machina has two HTTP APIs, one per layer:

| API | Served by | Base | Covers |
|---|---|---|---|
| Host (daemon) | `machina-daemon` on `:5092` | `https://<host>:5092/api/v1` | libvirt VMs, storage, networks, backups, consoles, host tools |
| Fleet (controller) | `machina-controller` on `:5093` | `http://127.0.0.1:5093/api/v1` | hosts, scheduling, HA, Fleet Cloud |

The daemon also proxies the controller API at `/api/v1/platform/controller/api/v1/...`, so a remote client can reach both
through port 5092. WebSocket endpoints (consoles, terminals) live under `/ws/v1`.

## OpenAPI documents

Both specs are generated from the route tables in the source by `scripts/generate-openapi.mjs`. They are committed in
[`api/`](../api/):

| File | Describes |
|---|---|
| [`api/openapi-daemon.json`](../api/openapi-daemon.json) | Host API |
| [`api/openapi-controller.json`](../api/openapi-controller.json) | Fleet API |

Each running service serves its own copy at `GET /api/v1/openapi.json`; the files are embedded into the binaries at build
time. The web console renders them under **API docs** (`/api-docs`).

The documents list every route, its methods and its path parameters, with a generic success, `401` and `500` response and a
free-form JSON body for `POST`, `PUT` and `PATCH`. They do not describe request and response schemas. For the exact shape
of a request, read the handler in `daemon/src/routes/` or `controller/src/api/`.

### Regenerating

After adding or changing a route:

```bash
cd web
npm run generate-openapi          # rewrites api/openapi-*.json and web/public/openapi.json
npm run generate-openapi:check    # exits non-zero when the committed files are stale
npm run api-ux-coverage           # rewrites api/api-ux-coverage.json and api/ux-coverage.md
npm run api-ux-coverage:check
```

`generate-openapi.mjs` also runs standalone: `node scripts/generate-openapi.mjs [--check]`. The coverage report maps API
routes to the screens that use them (`api/api-ux-route-manifest.json` is its hand-kept input). CI runs both checks as
advisory steps. Rebuild the daemon and controller afterwards, because the specs are embedded with `include_str!`.

## Authenticating

**Daemon, browser-style session.** Log in with a Linux account and keep the cookie:

```bash
curl -sk -c jar -X POST https://HOST:5092/api/v1/auth/login \
     -H 'content-type: application/json' -d '{"username":"alice","password":"PASS"}'
curl -sk -b jar https://HOST:5092/api/v1/vms
```

**Bearer token.** Both specs declare `bearerAuth` and `cookieAuth`. `machinactl` sends `MACHINA_API_TOKEN` as a bearer
token when it is set.

**Controller.** On the host itself, log in as `admin` (see [install.md](install.md#sign-in)):

```bash
TOKEN=$(curl -s -X POST http://127.0.0.1:5093/api/v1/auth/login -H 'Content-Type: application/json' \
        -d '{"username":"admin","password":"..."}' | jq -r .token)
curl -s -H "Authorization: Bearer $TOKEN" http://127.0.0.1:5093/api/v1/hosts
```

## Apps (experimental)

The controller has routes under `/api/v1/apps` for containers kept running across hosts. They have not yet fully compiled
or been tested. Routes, request body and roles are in [apps.md](apps.md#rest-api).

## Client libraries

| Client | Where |
|---|---|
| TypeScript SDK | [`sdk/typescript`](../sdk/typescript/README.md) |
| Python SDK (standard library only, controller API) | [`sdk/python`](../sdk/python/README.md) |
| Go SDK | [`sdk/go`](../sdk/go/README.md) |
| Terraform provider | [`terraform/machina`](../terraform/machina/README.md) |
| Command line | `machinactl` (`./machinactl help`) |

The controller also answers AWS-style query requests (EC2, Auto Scaling, ELBv2 and alarms) with SigV4 signing at
`/ec2` on port 5093; the implementation is in `controller/src/api/ec2/`.
