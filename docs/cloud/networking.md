# Networking, storage and time in the cloud

Provider documentation cited here was retrieved on 2026-12-20. Nothing in this page has been run on a real cloud; see claim C80 in `docs/claims.md`.

## Guest networking: routed or NAT, never bridged

Cloud networks forward only the instance's own MAC and IP address, so a guest bridged onto the VPC gets no connectivity. Use a libvirt NAT network (default) or a routed network behind the instance. `machinactl cloud check` warns (`network_bridge`) when the default route sits on a bridge.

Inbound traffic to a guest: forward ports on the host, or give the guest its own provider address, below.

## Per-VM addresses (floating addresses)

Give a guest a routable address by adding a secondary IP to the instance's network interface at the provider, then DNAT or route that address to the guest on the host. Machina does not call provider APIs; this is manual or Terraform work.

- AWS: secondary private IPv4 addresses on an ENI, each can carry an Elastic IP; the count depends on the instance type (https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/MultipleIP.html). Security groups apply per interface, not per address.
- GCP: alias IP ranges on the interface, reachable inside the VPC without extra routes; the page covers internal addresses only, so external access is not documented there (https://docs.cloud.google.com/vpc/docs/alias-ip). In-guest configuration is required.
- Azure: secondary IP configurations on the NIC, each can have a public IP; configure secondary private addresses in the OS, never the public one (https://learn.microsoft.com/en-us/azure/virtual-network/ip-services/virtual-network-network-interface-addresses).

## Overlay between zones and regions

The `machina-wg` WireGuard overlay (`netpol overlay enable --fleet`) joins hosts across zones, regions and clouds over UDP 51871. Its MTU follows the underlay: underlay MTU minus 80 bytes (WireGuard over IPv6, worst case), clamped to 1280..1420. Override with `MACHINA_OVERLAY_MTU` (1280..8920).

| Cloud | Documented MTU | Overlay MTU |
|-------|----------------|-------------|
| AWS | 1500 (internet, VPN, between regions), up to 9001 inside a VPC | 1420 |
| GCP | default VPC 1460 (range 1300 to 8896) | 1380 |
| Azure | 1500 default; recommends against raising it; MSS clamp 1350 for tunnels | 1420 |

## Firewall checklist

| Port | Where | Purpose |
|------|-------|---------|
| 22/tcp | operators only | SSH |
| 5092/tcp | operators only | UI and daemon |
| 5094/tcp | nodes to controller | join listener (token and pinned CA) |
| 50051-50052/tcp | controller to nodes | agent gRPC (mTLS) |
| 51871/udp | node to node | `machina-wg` overlay |
| 4250/tcp | node to node | VM policy mTLS |
| 49152-49215/tcp | node to node | live migration |

Never open 5093 (controller, loopback only).

## Storage and migration

Cloud instances share no disks. Local NVMe belongs to one instance, and a network disk attaches to one instance in one zone. Therefore:

- The migration pre-check returns a failing `cloud_storage` check when either host is a cloud host and the request neither sets `copy_storage=true` nor has an Atlas volume. DRS and consolidation never copy storage, so they will not move VMs between cloud nodes.
- With `copy_storage=true` the disks travel over the network. Cross-zone, cross-region and cross-cloud transfers can be billed by the provider.
- A VM on an Atlas, Ceph or NFS volume needs no copy.
- Local NVMe is lost when the instance stops on most clouds; keep backups elsewhere.

## Placement across zones

- A host without a rack label uses `<provider>/<zone>` as its failure domain, so anti-affinity spreads replicas across zones. A rack label overrides it.
- Cloud hosts carry derived tags `cloud/provider=`, `cloud/region=`, `cloud/zone=`. Tag a VM with one to prefer that location (the usual tag affinity bonus).

## Time

Migration, TLS and join tokens need a disciplined clock. `machinactl cloud check` warns (`time_sync`) when no daemon is running.

- AWS: `server 169.254.169.123 prefer iburst minpoll 4 maxpoll 4` (https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/configure-ec2-ntp.html)
- GCP: use `metadata.google.internal` as the only source (https://docs.cloud.google.com/compute/docs/instances/configure-ntp)
- Azure: `refclock PHC /dev/ptp_hyperv poll 3 dpoll -2 offset 0 stratum 2` and `makestep 1.0 -1` (https://learn.microsoft.com/en-us/azure/virtual-machines/linux/time-sync)
