#!/usr/bin/env bash
# Copyright 2026 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0
#
# Tests scripts/lib/cloud-ctl.sh against the fixtures the Rust tests use (core/tests/fixtures/cloud): a fake root tree per
# provider plus a local mock metadata server that checks the provider-required headers. No network, no root.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"; REPO="$(cd "$HERE/../.." && pwd)"
FX="$REPO/core/tests/fixtures/cloud"; LIB="$REPO/scripts/lib/cloud-ctl.sh"
T="$(mktemp -d)"; trap 'kill "${MOCK:-0}" 2>/dev/null; rm -rf "$T"' EXIT
fail=0; ok() { echo "ok   $1"; }; bad() { echo "FAIL $1"; fail=1; }
eq() { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1 (want '$3', got '$2')"; fi; }

# mock metadata server: serves the fixture files, enforces headers (AWS token, GCP flavor, Azure Metadata)
cat >"$T/mock.py" <<'PY'
import http.server, os, sys
FX = sys.argv[1]
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def send(self, code, body=""):
        self.send_response(code); self.end_headers(); self.wfile.write(body.encode())
    def rd(self, p): return open(os.path.join(FX, p)).read().strip()
    def do_PUT(self):
        if self.path == "/latest/api/token" and self.headers.get("X-aws-ec2-metadata-token-ttl-seconds"):
            return self.send(200, self.rd("aws/imds/token"))
        self.send(403)
    def do_GET(self):
        p = self.path
        aws = {"instance-id": "instance-id", "instance-type": "instance-type", "placement/region": "region",
               "placement/availability-zone": "az", "public-ipv4": "public-ipv4", "local-ipv4": "local-ipv4", "instance-life-cycle": "life-cycle"}
        if p.startswith("/latest/meta-data/"):
            if self.headers.get("X-aws-ec2-metadata-token") != self.rd("aws/imds/token"): return self.send(401)
            k = p[len("/latest/meta-data/"):]
            return self.send(200, self.rd("aws/imds/" + aws[k])) if k in aws else self.send(404)
        g = {"id": "id", "machine-type": "machine-type", "zone": "zone", "network-interfaces/0/access-configs/0/external-ip": "external-ip",
             "network-interfaces/0/ip": "ip", "scheduling/preemptible": "preemptible", "scheduling/provisioning-model": "provisioning-model"}
        pre = "/computeMetadata/v1/instance/"
        if p.startswith(pre):
            if self.headers.get("Metadata-Flavor") != "Google": return self.send(403)
            k = p[len(pre):]
            return self.send(200, self.rd("gcp/imds/" + g[k])) if k in g else self.send(404)
        if p.startswith("/metadata/instance"):
            if self.headers.get("Metadata") != "true": return self.send(400)
            return self.send(200, self.rd("azure/imds/instance.json"))
        self.send(404)
s = http.server.HTTPServer(("127.0.0.1", 0), H)
print(s.server_address[1], flush=True)
s.serve_forever()
PY
python3 "$T/mock.py" "$FX" >"$T/port" & MOCK=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do [ -s "$T/port" ] && break; sleep 0.3; done
PORT="$(cat "$T/port")"

mkroot() { # name flags kvm(0/1) modules...
    local r="$T/root-$1"; mkdir -p "$r/proc" "$r/sys/class/dmi" "$r/dev" "$r/var/lib/libvirt/images"
    cp -R "$FX/$1/dmi" "$r/sys/class/dmi/id" 2>/dev/null
    printf 'processor\t: 0\nflags\t\t: %s\n' "$2" >"$r/proc/cpuinfo"
    [ "$3" = 1 ] && : >"$r/dev/kvm"
    shift 3; local m; for m in "$@"; do mkdir -p "$r/sys/module/$m"; done
    echo "$r"
}
run() { MACHINA_CLOUD_ROOT="$1" MACHINA_CLOUD_IMDS_BASE="http://127.0.0.1:$PORT" bash "$LIB" check --json; }
field() { python3 -c "import json,sys; d=json.load(sys.stdin); print($1)"; }

for p in aws gcp azure digitalocean oci other; do
    r="$(mkroot $p 'fpu hypervisor vmx' 1 kvm kvm_intel vhost_net tun bridge)"
    j="$(run "$r")"; eq "provider $p" "$(echo "$j" | field 'd["provider"]')" "$p"
done
j="$(run "$(mkroot aws 'fpu hypervisor vmx' 1 kvm kvm_intel)")"
eq "aws instance"  "$(echo "$j" | field 'd["info"]["instance_id"]+" "+d["info"]["instance_type"]+" "+d["info"]["zone"]+" "+d["info"]["region"]')" "i-0123456789abcdef0 m8i.xlarge us-east-1b us-east-1"
eq "aws ips/spot"  "$(echo "$j" | field 'd["info"]["public_ip"]+" "+d["info"]["private_ip"]+" "+str(d["info"]["spot"])')" "203.0.113.10 10.0.1.25 True"
j="$(run "$(mkroot gcp 'fpu hypervisor vmx' 1 kvm kvm_intel)")"
eq "gcp instance"  "$(echo "$j" | field 'd["info"]["instance_type"]+" "+d["info"]["zone"]+" "+d["info"]["region"]+" "+str(d["info"]["spot"])')" "n2-standard-4 europe-west1-b europe-west1 True"
j="$(run "$(mkroot azure 'fpu hypervisor vmx' 1 kvm kvm_intel)")"
eq "azure instance" "$(echo "$j" | field 'd["info"]["instance_type"]+" "+d["info"]["zone"]+" "+d["info"]["region"]+" "+d["info"]["private_ip"]+" "+str(d["info"]["spot"])')" "Standard_D4s_v5 westeurope-2 westeurope 10.1.0.4 True"
eq "non-cloud makes no metadata request" "$(echo "$(run "$(mkroot other 'fpu vmx' 1 kvm kvm_intel)")" | field '"metadata_error" in d["info"]')" "False"

# failure + remediation text per provider
for pair in "aws:NestedVirtualization=enabled" "gcp:--enable-nested-virtualization" "azure:Nested Virtualization: Supported"; do
    p="${pair%%:*}"; needle="${pair#*:}"
    out="$(MACHINA_CLOUD_ROOT="$(mkroot $p 'fpu hypervisor' 0)" MACHINA_CLOUD_IMDS_BASE="http://127.0.0.1:$PORT" bash "$LIB" check)"; rc=$?
    eq "$p without vmx exits 1" "$rc" 1
    case "$out" in *"$needle"*) ok "$p remediation names $needle" ;; *) bad "$p remediation missing '$needle'" ;; esac
done
# unreachable metadata: warning, still exit 0 when KVM is fine
out="$(MACHINA_CLOUD_ROOT="$(mkroot gcp 'fpu hypervisor vmx' 1 kvm kvm_intel)" MACHINA_CLOUD_IMDS_BASE="http://127.0.0.1:9" bash "$LIB" check)"; rc=$?
eq "unreachable metadata still passes" "$rc" 0
case "$out" in *"did not answer"*) ok "unreachable metadata warns" ;; *) bad "no warning" ;; esac
# aws metadata that refuses the token is not retried as IMDSv1
j="$(MACHINA_CLOUD_ROOT="$(mkroot aws 'fpu hypervisor vmx' 1 kvm kvm_intel)" MACHINA_CLOUD_IMDS_BASE="http://127.0.0.1:$PORT/nope" bash "$LIB" check --json)"
eq "aws falls back to DMI facts" "$(echo "$j" | field 'd["info"]["instance_type"]')" "m8i.xlarge"

# time sync, MTU and bridge advice (stage 3)
r="$(mkroot gcp 'fpu hypervisor vmx' 1 kvm kvm_intel)"
mkdir -p "$r/proc/net" "$r/sys/class/net/br0/bridge"
printf 'Iface\tDestination\tGateway\tFlags\nbr0\t00000000\t0101A8C0\t0003\n' >"$r/proc/net/route"; echo 1460 >"$r/sys/class/net/br0/mtu"
j="$(run "$r")"
eq "gcp time hint" "$(echo "$j" | field '[c for c in d["checks"] if c["name"]=="time_sync"][0]["fix"]' | grep -c metadata.google.internal)" 1
eq "mtu follows underlay" "$(echo "$j" | field '[c for c in d["checks"] if c["name"]=="network_mtu"][0]["detail"]')" "br0 MTU 1460: machina-wg will use 1380 (Google's default VPC MTU is 1460; the overlay shrinks to fit)"
eq "bridge on a cloud warns" "$(echo "$j" | field '[c["status"] for c in d["checks"] if c["name"]=="network_bridge"][0]')" warn
mkdir -p "$r/run/chrony"; : >"$r/run/chrony/chronyd.pid"
eq "chrony running passes" "$(run "$r" | field '[c["status"] for c in d["checks"] if c["name"]=="time_sync"][0]')" pass
r="$(mkroot other 'fpu vmx' 1 kvm kvm_intel)"; mkdir -p "$r/proc/net" "$r/sys/class/net/br0/bridge"
printf 'Iface\tDestination\tGateway\tFlags\nbr0\t00000000\t0101A8C0\t0003\n' >"$r/proc/net/route"; echo 1500 >"$r/sys/class/net/br0/mtu"
eq "no network advice off-cloud" "$(run "$r" | field 'sum(1 for c in d["checks"] if c["name"] in ("network_mtu","network_bridge"))')" 0
exit $fail
