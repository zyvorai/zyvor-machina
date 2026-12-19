# Cloud readiness

Can this machine, running on AWS, Google Cloud or Azure, host KVM guests? And once it joins a fleet, where does the controller think it is?

(Not to be confused with [cloud-fabric.md](../cloud-fabric.md) or the Fleet Cloud pages, which are the cloud-style networking and compute APIs Machina itself offers on your own hosts.)

## Check a machine

```bash
machinactl cloud check            # human readable; exit 1 when a check fails
machinactl cloud check --json     # same facts for scripts
curl -sk https://localhost:5092/api/v1/host/cloud     # the daemon's answer (same JSON shape)
sudo machina-preflight --role agent                   # the installer's preflight carries the same provider hints
```

`machinactl cloud check` is pure shell and needs no running Machina (the installer calls the same code before any binary exists). The daemon and agent use the Rust twin in `core/src/cloud.rs`. Both are tested against the same fixture files.

### What it does

1. **Provider from DMI, no network.** `sys_vendor`, `product_name`, `board_asset_tag`, `chassis_asset_tag` under `/sys/class/dmi/id`:

   | Provider | Rule |
   |---|---|
   | AWS | `sys_vendor` contains "Amazon EC2", or (older Xen types) vendor `Xen` with a `board_asset_tag` starting `i-` |
   | GCP | `product_name` is "Google Compute Engine" or vendor is "Google" |
   | Azure | `chassis_asset_tag` is `7783-7084-3265-9085-8269-3286-77` |
   | DigitalOcean | `sys_vendor` contains "DigitalOcean" |
   | OCI | an asset tag contains `OracleCloud.com` |
   | other | anything else: no metadata request is ever made |

2. **Metadata, only for a recognised cloud**, 1.5 to 3 second timeouts, no proxy:

   | Provider | Request | Header |
   |---|---|---|
   | AWS | `PUT /latest/api/token`, then `GET /latest/meta-data/{instance-id,instance-type,placement/region,placement/availability-zone,public-ipv4,local-ipv4,instance-life-cycle}` | IMDSv2 session token. **IMDSv1 is never used**: if the token request is refused the check reports that and falls back to what DMI says (instance type, instance id) |
   | GCP | `GET /computeMetadata/v1/instance/{id,machine-type,zone,network-interfaces/0/...,scheduling/preemptible,scheduling/provisioning-model}` | `Metadata-Flavor: Google` |
   | Azure | `GET /metadata/instance?api-version=2021-02-01` | `Metadata: true` |

   Spot is true for AWS `instance-life-cycle: spot`, GCP `preemptible` TRUE or provisioning model SPOT/PREEMPTIBLE, Azure `priority` Spot (or Low). A closed or firewalled metadata service is a **warning**: the provider is still reported, region and zone stay empty.

3. **KVM readiness**: CPU `vmx`/`svm` flag, `/dev/kvm`, `kvm` + `kvm_intel`/`kvm_amd` loaded, networking modules, free space under `/var/lib/libvirt/images` (warn below 20 GiB, fail below 5), spot capacity, and the host's own `nested` module parameter (informational: it says whether guests *of this host* may run hypervisors).

   A virtual instance with no `vmx`/`svm` fails with the provider's remediation. A bare-metal instance is recognised by the missing CPU `hypervisor` flag (or an AWS `.metal` type name).

### What the provider documents (retrieved 2026-12-20)

Machina states only what these pages say. Sizes are not listed here or in code: look them up with the provider's own query.

- **AWS** ([nested virtualization](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/amazon-ec2-nested-virtualization.html)): supported on virtual instances of the families that page lists (at retrieval: M7i, M7i-flex, M8i, M8id, M8i-flex, C7i, C7i-flex, C8i, C8id, C8i-flex, R7i, R7iz, R8i, R8id, R8i-flex, X8i, I7i, I7ie); KVM and Hyper-V are the supported L1 hypervisors; enable with `--cpu-options NestedVirtualization=enabled` at launch or, on a stopped instance, `modify-instance-cpu-options --nested-virtualization enabled`; list supporting types with `describe-instance-types --filters Name=processor-info.supported-features,Values=nested-virtualization`. AWS recommends bare metal for performance-sensitive or latency-strict workloads. The list changes (the February 2026 launch covered fewer families than the page above): always ask the CLI.
- **GCP** ([overview](https://docs.cloud.google.com/compute/docs/instances/nested-virtualization/overview), [enabling](https://docs.cloud.google.com/compute/docs/instances/nested-virtualization/enabling)): `gcloud compute instances create ... --enable-nested-virtualization`; Intel needs Haswell or newer; only Linux KVM is supported as L1 hypervisor; not available on E2, memory-optimized series other than M4 and M4N, Arm, or AMD other than N4D; Google warns of 10% or more CPU-bound slowdown, more for I/O. Verify inside the VM with `grep -cwE 'vmx|svm' /proc/cpuinfo`. (An organization-policy constraint can also forbid it; the pages fetched do not name it, so check your org.)
- **Azure**: each size series page has a Feature support table with a "Nested Virtualization" row; for example the [Dsv5 page](https://learn.microsoft.com/en-us/azure/virtual-machines/sizes/general-purpose/dsv5-series) (updated 2026-07-27) says Supported. Check the page of the series you intend to use; the older Dv3/Ev3 announcement and community lists are not authoritative. No claim is made here about B-series or any series whose page was not read.
- **Metadata**: [EC2](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/instancedata-data-categories.html), [GCP](https://docs.cloud.google.com/compute/docs/metadata/predefined-metadata-keys), [Azure IMDS](https://learn.microsoft.com/en-us/azure/virtual-machines/instance-metadata-service).

DigitalOcean and OCI: detected and reported; no nested-virtualization statement is made (the pages were not reviewed). The remediation text says so.

## In the fleet

The agent reports the facts in `GetHostInfo` (cached 10 minutes; a failed metadata call keeps the last good answer). The controller stores them on the host (`cloud_provider`, `cloud_region`, `cloud_zone`, `cloud_instance_type`, `cloud_instance_id`, `cloud_spot`; migration 101 for SQLite and PostgreSQL) and returns them from `GET /api/v1/hosts`, `/hosts/{id}`, and `/hosts/{id}/detail`. `GET /api/v1/hosts?cloud_provider=aws&cloud_zone=us-east-1b` filters (any combination, exact match). The Hosts page shows provider / region / zone / Spot chips and provider and zone filters when any host reports a cloud.

An agent that reports no provider clears the stored fields, so a disk image moved off a cloud does not keep claiming a zone. An agent older than this change reports nothing and leaves them empty.

## Status

Unit and fixture tested only. The fixtures under `core/tests/fixtures/cloud` are **derived from the providers' documentation, not recorded from real instances**. Nothing here has run on a real cloud account. See claims C77 and C78 in [../claims.md](../claims.md).
