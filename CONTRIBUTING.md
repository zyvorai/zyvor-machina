# Contributing

1. Open an issue describing the behavior or change before sending a large PR.
2. Read [CLAUDE.md](CLAUDE.md) for the architecture (daemon, controller, agent, web), [docs/install.md](docs/install.md) for installing and [docs/tutorial.md](docs/tutorial.md) for a first deploy.
3. The Rust workspace needs Linux libvirt headers. Build on a Linux host or with `./scripts/deploy-remote.sh HOST USER --remote-build`; the web UI builds on macOS.
4. Before submitting a PR, run the same gates CI runs:
   - `make fmt-check`, `make lint`, `make test`
   - `cd web && npm run build && npm test`
   - `./scripts/add-spdx.py --check`
   - `python3 scripts/check-doc-links.py` (when you touched Markdown)
5. If you change a user-facing behaviour or setting, update the matching page in [docs/](docs/README.md) in the same PR.
6. Contributions are accepted under the [Zyvor Production Licence v2.0](LICENSE). New source files carry the two-line header `./scripts/add-spdx.py` writes:

   ```
   // Copyright 2026 Zyvor AI Labs · https://zyvor.dev
   // SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0
   ```
