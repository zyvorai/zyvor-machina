# Azure

Retrieved 2026-12-20. Not run on a real subscription.

- Nested virtualization: each VM series page has a "Nested Virtualization" row; for example Dsv5 lists Supported. Choose a series that does.
- The Terraform module is `deploy/terraform/cloud/azure` (no managed identity, NSGs limited to Machina's ports).
- MTU 1500; Azure recommends against raising it. Per-guest addresses use secondary IP configurations; time uses the host PTP clock `/dev/ptp_hyperv`: see [networking.md](networking.md).
