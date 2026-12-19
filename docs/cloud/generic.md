# Any other cloud-init cloud

Machina needs only a Linux instance with `/dev/kvm` (a bare-metal type, or a type with nested virtualization) and the ports in [networking.md](networking.md).

1. `machinactl cloud check` tells you whether KVM is usable and what to change. An unrecognised provider is reported as "other" and no metadata request is made.
2. Install with `install.sh` (controller) and join nodes with a single-use token (`scripts/cloud/join-nodes.sh`, or `deploy/ansible`).
3. DigitalOcean and OCI are detected from DMI; their metadata is not queried yet, so zone and region labels stay empty. Set the `rack` label by hand to get failure-domain spreading.
4. Pass `scripts/cloud/qualify.sh` before trusting a node.
