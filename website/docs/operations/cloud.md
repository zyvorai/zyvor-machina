---
title: Running in the cloud
description: Machina on AWS, Google Cloud and Azure, with readiness checks, Terraform and zone-aware placement.
---

# Running in the cloud

Machina runs on AWS, Google Cloud and Azure instances as a single node or a controller plus agents. Run `machinactl cloud check` on an instance to see whether KVM works and what to fix.

Cloud hosts report provider, region and zone to the controller. A host without a rack label uses its zone as its failure domain, VMs can be steered with `cloud/zone=` tags, and migration between cloud hosts needs `copy_storage` or a network volume because cloud instances share no disks.

Status: not yet run on a real cloud. The support matrix, provider pages, networking, hardening and troubleshooting are in the repository under `docs/cloud/`.
