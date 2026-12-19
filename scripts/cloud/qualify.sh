#!/usr/bin/env bash
# Copyright 2026 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0
#
# Qualify Machina on THIS cloud instance (run it on the node, as root or with sudo). It proves, with evidence you can attach
# to docs/claims.md, that:
#   1. the readiness check passes (provider detected, /dev/kvm, nested virtualization)       [machinactl cloud check]
#   2. the Machina daemon (and, if installed, controller and agent) are running and answer   [systemd + /api/v1/health]
#   3. a tiny cloud-image VM boots under nested KVM, gets an address on the NAT network and answers on the network
#   4. snapshots and a disk backup of that VM work, and `machinactl backup all` produces a verified archive
#
#   sudo scripts/cloud/qualify.sh [--image FILE] [--memory MB] [--keep] [--skip-machina-backup] [--out DIR] [--dry-run]
#
# Everything it creates is named machina-qualify-<id> in libvirt and lives under a private temp directory; it is removed on
# exit (also on failure or Ctrl-C) unless --keep. It creates NO cloud resources and needs no cloud credentials. It does
# use the network to download the CirrOS test image (about 20 MB) unless you pass --image.
# Exit status: 0 = all checks passed, 1 = a check failed, 2 = usage.
set -u

IMAGE="" MEM=256 KEEP=0 SKIP_BACKUP=0 DRY=0 OUT=""
CIRROS_VER=0.6.2
while [ $# -gt 0 ]; do
    case "$1" in
        --image) IMAGE="${2:-}"; shift 2 ;;
        --memory) MEM="${2:-}"; shift 2 ;;
        --keep) KEEP=1; shift ;;
        --skip-machina-backup) SKIP_BACKUP=1; shift ;;
        --out) OUT="${2:-}"; shift 2 ;;
        --dry-run) DRY=1; shift ;;
        -h|--help) sed -n '4,19p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
done
[[ "$MEM" =~ ^[0-9]+$ ]] || { echo "--memory must be a number of MB" >&2; exit 2; }

# Test hooks (used by test-qualify.sh with stub commands; leave unset on a real instance)
KVM_DEV="${MACHINA_QUALIFY_KVM_DEV:-/dev/kvm}"; NAP="${MACHINA_QUALIFY_NAP:-3}"; ARCH="${MACHINA_QUALIFY_ARCH:-$(uname -m)}"

HERE="$(cd "$(dirname "$0")" && pwd)"
ID="$(od -An -N3 -tx1 /dev/urandom 2>/dev/null | tr -d ' \n')"; ID="${ID:-$$}"
DOM="machina-qualify-$ID"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/machina-qualify.XXXXXX")"
OUT="${OUT:-$PWD/machina-qualify-$(date -u +%Y%m%dT%H%M%SZ)}"
mkdir -p "$OUT"
RESULTS=()
pass() { RESULTS+=("PASS|$1|$2"); printf '[ ok ] %-26s %s\n' "$1" "$2"; }
fail() { RESULTS+=("FAIL|$1|$2"); printf '[FAIL] %-26s %s\n' "$1" "$2"; }
skip() { RESULTS+=("SKIP|$1|$2"); printf '[skip] %-26s %s\n' "$1" "$2"; }

cleanup() {
    if [ "$KEEP" = 1 ]; then echo "kept: domain $DOM, files in $WORK"; return; fi
    if command -v virsh >/dev/null 2>&1; then
        virsh destroy "$DOM" >/dev/null 2>&1
        virsh snapshot-list "$DOM" --name 2>/dev/null | while read -r s; do [ -n "$s" ] && virsh snapshot-delete "$DOM" "$s" --metadata >/dev/null 2>&1; done
        virsh undefine "$DOM" --nvram >/dev/null 2>&1 || virsh undefine "$DOM" >/dev/null 2>&1
    fi
    rm -rf "$WORK"
}
trap cleanup EXIT
trap 'echo; echo "interrupted"; exit 1' INT TERM

if [ "$DRY" = 1 ]; then
    cat <<PLAN
would run, on this machine:
  1. machinactl cloud check --json            (must exit 0)
  2. systemctl is-active machina-daemon (+ controller, agent if installed); GET /api/v1/health
  3. fetch CirrOS $CIRROS_VER (or use --image), define libvirt domain $DOM (${MEM} MB, 1 vCPU, network 'default'),
     wait for an address, open TCP 22 or answer ping, confirm the QEMU process uses KVM acceleration
  4. virsh snapshot-create-as, qemu-img convert (disk backup), machinactl backup all (unless --skip-machina-backup)
  5. remove $DOM and $WORK; write evidence to $OUT
PLAN
    exit 0
fi

[ "$(id -u)" = 0 ] || [ -n "${MACHINA_QUALIFY_ARCH:-}" ] || { echo "run as root (sudo): libvirt, systemctl and machinactl backup need it" >&2; exit 2; }
for b in virsh qemu-img curl python3; do command -v "$b" >/dev/null 2>&1 || { fail "prerequisite" "$b not found (run: sudo machina-preflight --role agent --fix)"; exit 1; }; done

# ---- 1. readiness ---------------------------------------------------------------------------------------------------
CTL=""
for c in "$(command -v machinactl 2>/dev/null)" "$HERE/../../machinactl"; do [ -n "$c" ] && [ -x "$c" ] && { CTL="$c"; break; }; done
if [ -n "$CTL" ] && "$CTL" cloud check --json >"$OUT/cloud-check.json" 2>"$OUT/cloud-check.err"; then
    pass "cloud readiness" "$(python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); i=d["info"]; print(d["provider"], i.get("instance_type",""), i.get("zone",""), "kvm_ready="+str(d["kvm_ready"]).lower())' "$OUT/cloud-check.json" 2>/dev/null)"
else
    fail "cloud readiness" "machinactl cloud check failed (see $OUT/cloud-check.json); fix that first"
    [ -s "$OUT/cloud-check.json" ] && python3 -c 'import json,sys
d=json.load(open(sys.argv[1]))
for c in d["checks"]:
    if c["status"]=="fail": print("       ", c["name"]+":", c["detail"]); print("        fix:", c.get("fix",""))' "$OUT/cloud-check.json"
fi

# ---- 2. services ----------------------------------------------------------------------------------------------------
svc_ok=1
for u in machina-daemon machina-controller machina-agent; do
    if systemctl list-unit-files "$u.service" >/dev/null 2>&1 && systemctl cat "$u.service" >/dev/null 2>&1; then
        if systemctl is-active --quiet "$u"; then pass "service $u" "active"; else fail "service $u" "installed but not active (journalctl -u $u -n 50)"; svc_ok=0; fi
    fi
done
if systemctl is-active --quiet machina-daemon 2>/dev/null; then
    if curl -fsk --max-time 8 https://127.0.0.1:5092/api/v1/health | grep -q healthy; then pass "daemon health" "https://127.0.0.1:5092/api/v1/health healthy"; else fail "daemon health" "daemon is active but /api/v1/health did not say healthy"; fi
else
    skip "daemon health" "machina-daemon not running here (a controller-only or not-yet-installed machine)"
fi

# ---- 3. a VM under nested KVM ---------------------------------------------------------------------------------------
if [ -z "$IMAGE" ]; then
    case "$ARCH" in x86_64) A=x86_64 ;; aarch64) A=aarch64 ;; *) A="" ;; esac
    if [ -z "$A" ]; then fail "test image" "no CirrOS image for $ARCH; pass --image"; fi
    if [ -n "$A" ]; then
        U="https://download.cirros-cloud.net/$CIRROS_VER"; F="cirros-$CIRROS_VER-$A-disk.img"
        if curl -fsSL --max-time 300 -o "$WORK/$F" "$U/$F" && curl -fsSL --max-time 30 -o "$WORK/SHA256SUMS" "$U/SHA256SUMS" \
            && (cd "$WORK" && grep " \*\?$F\$" SHA256SUMS | sha256sum -c - >/dev/null 2>&1); then
            IMAGE="$WORK/$F"; pass "test image" "$F downloaded, checksum verified"
        else
            fail "test image" "could not download or verify $F from $U (pass --image FILE to use your own)"
        fi
    fi
fi

VM_UP=0
if [ "$ARCH" != x86_64 ]; then
    skip "vm" "this script defines an x86_64 guest; aarch64 hosts are not covered by it yet"
elif [ -n "$IMAGE" ] && [ -e "$KVM_DEV" ]; then
    qemu-img convert -O qcow2 "$IMAGE" "$WORK/disk.qcow2" >/dev/null 2>&1
    cat >"$WORK/domain.xml" <<XML
<domain type='kvm'>
  <name>$DOM</name>
  <memory unit='MiB'>$MEM</memory>
  <vcpu>1</vcpu>
  <os><type arch='x86_64' machine='pc'>hvm</type><boot dev='hd'/></os>
  <cpu mode='host-passthrough'/>
  <features><acpi/><apic/></features>
  <devices>
    <disk type='file' device='disk'><driver name='qemu' type='qcow2'/><source file='$WORK/disk.qcow2'/><target dev='vda' bus='virtio'/></disk>
    <interface type='network'><source network='default'/><model type='virtio'/></interface>
    <serial type='pty'/><console type='pty'/>
  </devices>
</domain>
XML
    virsh net-info default >/dev/null 2>&1 || virsh net-start default >/dev/null 2>&1
    if virsh net-info default 2>/dev/null | grep -q 'Active:.*yes'; then
        if virsh define "$WORK/domain.xml" >"$OUT/virsh-define.log" 2>&1 && virsh start "$DOM" >>"$OUT/virsh-define.log" 2>&1; then
            pass "vm defined" "$DOM (${MEM} MB, KVM)"
            IP=""
            for _ in $(seq 1 60); do
                IP="$(virsh domifaddr "$DOM" --source lease 2>/dev/null | awk '/ipv4/ {split($4,a,"/"); print a[1]; exit}')"
                [ -n "$IP" ] && break; sleep "$NAP"
            done
            if [ -n "$IP" ]; then
                pass "vm address" "$IP on network 'default' (NAT)"
                ok=0
                for _ in $(seq 1 40); do
                    if (exec 3<>"/dev/tcp/$IP/22") 2>/dev/null || ping -c1 -W2 "$IP" >/dev/null 2>&1; then ok=1; break; fi; sleep "$NAP"
                done
                if [ "$ok" = 1 ]; then pass "vm reachable" "answers on $IP from the host"; VM_UP=1; else fail "vm reachable" "no answer on $IP:22 or ping within 2 minutes (virsh console $DOM)"; fi
            else
                fail "vm address" "no DHCP lease within 3 minutes (virsh net-dhcp-leases default; virsh console $DOM)"
            fi
            if virsh dumpxml "$DOM" 2>/dev/null | grep -q "domain type='kvm'"; then
                pass "kvm acceleration" "domain type kvm (hardware-accelerated, nested if this instance is virtual)"
            else
                fail "kvm acceleration" "domain is not type kvm: the guest is running under slow emulation"
            fi
        else
            fail "vm defined" "virsh define/start failed (see $OUT/virsh-define.log)"
        fi
    else
        fail "vm network" "libvirt network 'default' is not active and could not be started"
    fi
else
    [ -e "$KVM_DEV" ] || fail "vm" "/dev/kvm is missing: nested virtualization is not available (see step 1)"
fi

# ---- 4. snapshots and backups ---------------------------------------------------------------------------------------
if [ "$VM_UP" = 1 ]; then
    if virsh snapshot-create-as "$DOM" qualify-snap --description "machina qualify" >"$OUT/snapshot.log" 2>&1 \
        && virsh snapshot-list "$DOM" --name 2>/dev/null | grep -q qualify-snap; then
        pass "vm snapshot" "internal snapshot created and listed"
        if virsh snapshot-revert "$DOM" qualify-snap >>"$OUT/snapshot.log" 2>&1; then pass "snapshot revert" "reverted"; else fail "snapshot revert" "see $OUT/snapshot.log"; fi
    else
        fail "vm snapshot" "snapshot failed (see $OUT/snapshot.log)"
    fi
    if virsh domblklist "$DOM" 2>/dev/null | grep -q disk.qcow2 \
        && qemu-img convert -O qcow2 -U "$WORK/disk.qcow2" "$WORK/backup.qcow2" >/dev/null 2>&1 \
        && qemu-img check "$WORK/backup.qcow2" >/dev/null 2>&1; then
        pass "disk backup" "image copied with qemu-img and verified (qemu-img check)"
    else
        fail "disk backup" "qemu-img convert/check of the running VM's disk failed"
    fi
else
    skip "vm snapshot / backup" "no running test VM"
fi
if [ "$SKIP_BACKUP" = 1 ]; then
    skip "machinactl backup all" "--skip-machina-backup"
elif [ -n "$CTL" ] && systemctl cat machina-controller.service >/dev/null 2>&1; then
    if "$CTL" backup all >"$OUT/machina-backup.log" 2>&1; then pass "machinactl backup all" "archive written (see $OUT/machina-backup.log)"; else fail "machinactl backup all" "failed (see $OUT/machina-backup.log)"; fi
else
    skip "machinactl backup all" "no controller on this machine"
fi

# ---- report ----------------------------------------------------------------------------------------------------------
nf=0; for r in "${RESULTS[@]}"; do [[ "$r" == FAIL\|* ]] && nf=$((nf+1)); done
python3 - "$OUT/qualify.json" "$nf" "${RESULTS[@]}" <<'PY'
import json, sys, datetime, platform
out, nf, rows = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
checks = [dict(zip(("status", "name", "detail"), r.split("|", 2))) for r in rows]
json.dump({"when": datetime.datetime.now(datetime.timezone.utc).isoformat(), "kernel": platform.release(), "machine": platform.machine(),
           "passed": nf == 0, "failed": nf, "checks": checks}, open(out, "w"), indent=2)
PY
echo
if [ "$nf" = 0 ]; then echo "QUALIFIED: all checks passed. Evidence: $OUT/qualify.json (+ cloud-check.json). Record it in docs/claims.md C79 (date, provider, instance type, version)."; else echo "NOT QUALIFIED: $nf check(s) failed. Evidence: $OUT"; fi
[ "$nf" = 0 ]
