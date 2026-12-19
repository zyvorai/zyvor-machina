#!/bin/bash
# Machina node first boot (cloud-init). Prepares the machine only. It deliberately does NOT join the fleet: a join token
# put in user-data would sit in the cloud's metadata service, the instance definition and Terraform state in clear. The
# join is done after apply by scripts/cloud/join-nodes.sh, which mints a single-use token and sends it over SSH (stdin).
set -euo pipefail
exec > >(tee -a /var/log/machina-bootstrap.log) 2>&1
# Some clouds (GCP startup scripts) run this on every boot: do the work once.
[ -f /var/lib/machina-bootstrap-done ] && exit 0
export DEBIAN_FRONTEND=noninteractive
if command -v apt-get >/dev/null 2>&1; then
  apt-get update -y
  apt-get install -y curl ca-certificates python3
elif command -v dnf >/dev/null 2>&1; then
  dnf install -y curl ca-certificates python3
fi
# kvm modules are loaded when the join installs libvirt; loading them now makes a nested-virtualization problem show up here
modprobe kvm_intel 2>/dev/null || modprobe kvm_amd 2>/dev/null || true
if [ -e /dev/kvm ]; then echo "kvm: ok" >> /var/log/machina-bootstrap.log; else echo "kvm: /dev/kvm MISSING (nested virtualization not enabled for this instance type?)" >> /var/log/machina-bootstrap.log; fi

touch /var/lib/machina-bootstrap-done
