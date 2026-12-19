# Hardening in the cloud

Not tested on a real cloud. The nftables rule below was not syntax-checked (no root on the build host).

## The metadata service is reachable from guests

A NAT or routed guest reaches `169.254.169.254` through the host. On AWS, the link-local services run on the underlying host and security groups and network ACLs do not filter that traffic (AWS docs, retrieved 2026-12-20); the instance's role credentials sit behind it. A guest should never read them.

- AWS: the Terraform module sets IMDSv2 only with hop limit 1, so a guest's forwarded request does not get a token reply. Keep that on instances you create by hand.
- Block it on the host for every cloud:

```
table inet machina_cloud_guard {
  chain forward {
    type filter hook forward priority -10; policy accept;
    ip daddr 169.254.169.254 counter drop comment "guests must not reach the instance metadata service"
  }
}
```

Load with `nft -f`, persist in `/etc/nftables.conf`, then from a guest check that `curl -m3 http://169.254.169.254/` fails. The `forward` hook only sees guest traffic; the host's own requests (Machina's readiness check) use `output` and keep working.

## Other

- Attach no instance role, service account or managed identity unless you need one (the modules attach none).
- Keep 5092 and SSH limited to your own addresses; the modules reject `0.0.0.0/0`.
- Join tokens are single use and sent over SSH, never in user-data or metadata.
