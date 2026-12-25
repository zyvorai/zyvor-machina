# Develop Machina

Build and test the Rust workspace and the web UI.

[Back to the README](../README.md)

The Rust workspace needs Linux libvirt headers, so build on Linux (or use `./scripts/deploy-remote.sh user@host --remote-build`
from a Mac). The web UI builds anywhere.

```bash
make build && make test && make lint       # Rust workspace (Linux)
cd web && npm install && npm run dev       # UI on :3000, proxied to a daemon on :5092
cd web && npm test && npm run build        # vitest, typecheck, bundle
```

See [CONTRIBUTING.md](../CONTRIBUTING.md). Report vulnerabilities privately as described in [SECURITY.md](../SECURITY.md).
