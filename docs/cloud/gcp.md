# Google Cloud

Retrieved 2026-12-20. Not run on a real project.

- Nested virtualization: `--enable-nested-virtualization`; Intel Haswell or newer; not on E2, memory-optimized types other than M4/M4N, Arm, or AMD other than N4D; Google documents a slowdown of 10% or more.
- The Terraform module is `deploy/terraform/cloud/gcp` (no service-account scopes, Cloud NAT, no world-open firewall).
- The default VPC MTU is 1460, so the overlay uses 1380 (automatic).
- Per-guest addresses use alias IP ranges, time uses `metadata.google.internal`: see [networking.md](networking.md).
