# Machina documentation

| Page | Read it to |
|---|---|
| [install.md](install.md) | Install from source, the release tarball or packages; sign in; join nodes; upgrade; back up |
| [tutorial.md](tutorial.md) | Create a first VM, open a console, add a host to a fleet, back up |
| [apps.md](apps.md) | Experimental, not yet tested: keep containers running across hosts with `machinactl app` |
| [develop.md](develop.md) | Build and test the Rust workspace and the web UI |
| [reference/configuration.md](reference/configuration.md) | Look up a setting in `/etc/machina/config.toml` or an environment file |
| [api.md](api.md) | Use the REST API and its OpenAPI documents |

Also useful: `./machinactl help` for every command, [CHANGELOG.md](../CHANGELOG.md) for what changed in each release,
[CLAUDE.md](../CLAUDE.md) for the architecture and code conventions, and the [project website](https://zyvorai.github.io/zyvor-machina/).

These pages are checked by `python3 scripts/check-doc-links.py`.
