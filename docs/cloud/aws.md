# AWS

Retrieved 2026-12-20. Not run on a real account.

- Nested virtualization: supported only on the instance families the AWS page lists; enable it at launch with `--cpu-options NestedVirtualization=enabled` (or `modify-instance-cpu-options`). List capable types: `aws ec2 describe-instance-types --filters Name=processor-info.supported-features,Values=nested-virtualization`. Bare-metal types need no nesting.
- The Terraform module is `deploy/terraform/cloud/aws` (IMDSv2 only, hop limit 1, encrypted gp3).
- Detection uses DMI and IMDSv2 only; IMDSv1 is never used.
- Secondary IPs and Elastic IPs per guest, MTU 1500 (9001 jumbo in a VPC), time server 169.254.169.123: see [networking.md](networking.md).
