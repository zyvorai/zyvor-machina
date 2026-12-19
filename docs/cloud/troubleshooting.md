# Troubleshooting

| Symptom | Cause and fix |
|---|---|
| `/dev/kvm` missing | the type has no nested virtualization; `machinactl cloud check` names the provider flag (see aws.md, gcp.md, azure.md) |
| guests have no network | the default route is on a bridge; use libvirt NAT or routed (networking.md) |
| overlay peers connect but large transfers stall | MTU mismatch: check `machinactl cloud check` `network_mtu`; set `MACHINA_OVERLAY_MTU` lower |
| migration refused with `cloud_storage` | pass `copy_storage=true` or use a network volume (networking.md) |
| `time_sync` warning | configure the provider's time source (networking.md) |
| zone labels empty | metadata unreachable or unrecognised provider; the last good answer is kept for 10 minutes |
| join fails | token expired (1 hour) or port 5094 closed between node and controller |
