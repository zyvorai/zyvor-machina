# VM Network Policies

## Purpose

VM network policies decide which VM may talk to which, in both directions, using the CiliumNetworkPolicy schema. They compile into the eBPF edge Machina attaches to each VM's network interface; Cilium does not need to be installed.

## How to get there

- Route: `/platform/zyra/security/network-policies`
- Search: press ⌘K (Ctrl+K) and type **VM Network Policies**

## What you can do

- Write or paste policy YAML and use the dry-run preview to see which VMs and rules it selects.
- Test a connection (source, destination, port) against the policy set before enforcing anything.
- Browse endpoints and label selectors, and watch live connections in the Flows terminal.
- See [VM network policy](../../../ebpf/vm-network-policy.md) for the supported fields and how enforcement fails open.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
