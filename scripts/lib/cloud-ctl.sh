#!/usr/bin/env bash
# Copyright 2026 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0
#
# Cloud detection and KVM readiness for machinactl and the installer's preflight. Shell twin of
# core/src/cloud.rs (the daemon and agent use that one): same DMI rules, same metadata paths and headers, same checks,
# tested against the same fixtures (core/tests/fixtures/cloud, see scripts/cloud/test-cloud-ctl.sh).
# It exists because the installer runs before any Machina binary does.
#
# Test hooks: MACHINA_CLOUD_ROOT (prefix for /sys, /proc, /dev; default empty = the real machine) and
# MACHINA_CLOUD_IMDS_BASE (default http://169.254.169.254).
#
# Library: source it, then call `cloud_check` (fills CLOUD_* and CLOUD_RESULTS) or `cloud_main check [--json]`.

CLOUD_ROOT="${MACHINA_CLOUD_ROOT:-}"
CLOUD_IMDS="${MACHINA_CLOUD_IMDS_BASE:-http://169.254.169.254}"

cloud_dmi() { local f="$CLOUD_ROOT/sys/class/dmi/id/$1"; [ -r "$f" ] && tr -d '\n' <"$f"; return 0; }

# Provider from DMI alone: aws gcp azure digitalocean oci other. Never touches the network.
cloud_provider() {
    local vendor product board chassis lv lp
    vendor="$(cloud_dmi sys_vendor)"; product="$(cloud_dmi product_name)"
    board="$(cloud_dmi board_asset_tag)"; chassis="$(cloud_dmi chassis_asset_tag)"
    lv="$(printf '%s' "$vendor" | tr '[:upper:]' '[:lower:]')"; lp="$(printf '%s' "$product" | tr '[:upper:]' '[:lower:]')"
    if [ "$chassis" = "7783-7084-3265-9085-8269-3286-77" ]; then echo azure
    elif [[ "$chassis$board" == *OracleCloud.com* ]]; then echo oci
    elif [[ "$lv" == *"amazon ec2"* ]] || { [ "$lv" = xen ] && [[ "$board" == i-* ]]; }; then echo aws
    elif [ "$lp" = "google compute engine" ] || [ "$lv" = google ]; then echo gcp
    elif [[ "$lv" == *digitalocean* ]]; then echo digitalocean
    else echo other; fi
}

_cget() { curl -fsS --noproxy '*' --connect-timeout 2 -m 3 "$@" 2>&1; }

CLOUD_PROVIDER=other CLOUD_INSTANCE_ID="" CLOUD_INSTANCE_TYPE="" CLOUD_REGION="" CLOUD_ZONE=""
CLOUD_PUBLIC_IP="" CLOUD_PRIVATE_IP="" CLOUD_SPOT=false CLOUD_META_ERR=""

# Ask the provider's metadata service (only when DMI named a provider). Problems land in CLOUD_META_ERR.
cloud_metadata() {
    local base="${CLOUD_IMDS%/}" tok v
    case "$CLOUD_PROVIDER" in
    aws)
        # IMDSv2 only; IMDSv1 is deliberately not used.
        if ! tok="$(_cget -X PUT -H 'X-aws-ec2-metadata-token-ttl-seconds: 60' "$base/latest/api/token")"; then
            CLOUD_META_ERR="imds token: ${tok:0:120}"
        else
            local m="$base/latest/meta-data" h="X-aws-ec2-metadata-token: $tok"
            CLOUD_INSTANCE_ID="$(_cget -H "$h" "$m/instance-id")" || { CLOUD_META_ERR="instance-id: ${CLOUD_INSTANCE_ID:0:120}"; CLOUD_INSTANCE_ID=""; }
            CLOUD_INSTANCE_TYPE="$(_cget -H "$h" "$m/instance-type")" || CLOUD_INSTANCE_TYPE=""
            CLOUD_REGION="$(_cget -H "$h" "$m/placement/region")" || CLOUD_REGION=""
            CLOUD_ZONE="$(_cget -H "$h" "$m/placement/availability-zone")" || CLOUD_ZONE=""
            CLOUD_PUBLIC_IP="$(_cget -H "$h" "$m/public-ipv4")" || CLOUD_PUBLIC_IP=""
            CLOUD_PRIVATE_IP="$(_cget -H "$h" "$m/local-ipv4")" || CLOUD_PRIVATE_IP=""
            v="$(_cget -H "$h" "$m/instance-life-cycle")" && [ "$v" = spot ] && CLOUD_SPOT=true
        fi
        # DMI fills what a closed metadata service withholds
        [ -n "$CLOUD_INSTANCE_TYPE" ] || CLOUD_INSTANCE_TYPE="$(cloud_dmi product_name)"
        [ -n "$CLOUD_INSTANCE_ID" ] || { v="$(cloud_dmi board_asset_tag)"; [[ "$v" == i-* ]] && CLOUD_INSTANCE_ID="$v"; }
        ;;
    gcp)
        local g="$base/computeMetadata/v1/instance" h="Metadata-Flavor: Google" z p pre
        CLOUD_INSTANCE_ID="$(_cget -H "$h" "$g/id")" || { CLOUD_META_ERR="id: ${CLOUD_INSTANCE_ID:0:120}"; CLOUD_INSTANCE_ID=""; }
        if [ -n "$CLOUD_INSTANCE_ID" ]; then
            v="$(_cget -H "$h" "$g/machine-type")" && CLOUD_INSTANCE_TYPE="${v##*/}"
            z="$(_cget -H "$h" "$g/zone")" && CLOUD_ZONE="${z##*/}"
            CLOUD_REGION="${CLOUD_ZONE%-*}"
            CLOUD_PUBLIC_IP="$(_cget -H "$h" "$g/network-interfaces/0/access-configs/0/external-ip")" || CLOUD_PUBLIC_IP=""
            CLOUD_PRIVATE_IP="$(_cget -H "$h" "$g/network-interfaces/0/ip")" || CLOUD_PRIVATE_IP=""
            pre="$(_cget -H "$h" "$g/scheduling/preemptible")" || pre=""
            p="$(_cget -H "$h" "$g/scheduling/provisioning-model")" || p=""
            case "$(printf '%s %s' "$pre" "$p" | tr '[:upper:]' '[:lower:]')" in *true*|*spot*|*preemptible*) CLOUD_SPOT=true ;; esac
        fi
        ;;
    azure)
        local doc
        if ! doc="$(_cget -H 'Metadata: true' "$base/metadata/instance?api-version=2021-02-01")"; then
            CLOUD_META_ERR="instance: ${doc:0:120}"
        else
            # python3 is already required by preflight --json; parse once, emit shell-safe lines
            local out
            out="$(printf '%s' "$doc" | python3 -c '
import json,sys
d=json.load(sys.stdin)
c=d.get("compute",{}); n=(d.get("network",{}).get("interface") or [{}])[0].get("ipv4",{}).get("ipAddress") or [{}]
z=c.get("zone","")
print(c.get("vmId","")); print(c.get("vmSize","")); print(c.get("location",""))
print((c.get("location","")+"-"+z) if z else "")
print(n[0].get("publicIpAddress","")); print(n[0].get("privateIpAddress",""))
print("true" if str(c.get("priority","")).lower() in ("spot","low") else "false")' 2>/dev/null)" || out=""
            if [ -z "$out" ]; then CLOUD_META_ERR="azure imds: unparseable response"; else
                { IFS= read -r CLOUD_INSTANCE_ID; IFS= read -r CLOUD_INSTANCE_TYPE; IFS= read -r CLOUD_REGION; IFS= read -r CLOUD_ZONE
                  IFS= read -r CLOUD_PUBLIC_IP; IFS= read -r CLOUD_PRIVATE_IP; IFS= read -r CLOUD_SPOT; } <<<"$out"
                [ -n "$CLOUD_INSTANCE_ID" ] || CLOUD_META_ERR="azure imds: no compute.vmId"
            fi
        fi
        ;;
    esac
}

# Provider-specific remediation for "no usable KVM". Facts from the providers' documentation (retrieved 2026-12-20,
# URLs in docs/cloud/); sizes are never listed, only how to look them up.
cloud_kvm_hint() {
    case "$CLOUD_PROVIDER" in
    aws) echo "AWS: use a bare-metal (.metal) instance type, or a virtual type that supports nested virtualization and enable it (aws ec2 run-instances --cpu-options NestedVirtualization=enabled, or modify-instance-cpu-options --nested-virtualization enabled on a stopped instance). List supporting types with: aws ec2 describe-instance-types --filters Name=processor-info.supported-features,Values=nested-virtualization. This instance type is '$CLOUD_INSTANCE_TYPE'. Docs: https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/amazon-ec2-nested-virtualization.html" ;;
    gcp) echo "GCP: create the VM with --enable-nested-virtualization (Intel needs Haswell or newer). Per Google's page it is not available on E2, most memory-optimized series (M4 and M4N excepted), Arm, or AMD other than N4D. This machine type is '$CLOUD_INSTANCE_TYPE'. Docs: https://docs.cloud.google.com/compute/docs/instances/nested-virtualization/overview" ;;
    azure) echo "Azure: pick a size whose series page lists 'Nested Virtualization: Supported' in its Feature support table (for example the Dsv5 page does). This size is '$CLOUD_INSTANCE_TYPE'. Docs: https://learn.microsoft.com/en-us/azure/virtual-machines/sizes/overview" ;;
    digitalocean) echo "DigitalOcean: Droplets do not document nested virtualization; use a different provider or bare metal, or test with scripts/cloud/qualify.sh." ;;
    oci) echo "OCI: use a bare-metal shape (BM.*) for KVM guests; check Oracle's documentation for nested virtualization on virtual shapes." ;;
    *) echo "Enable hardware virtualization in the BIOS/hypervisor and load kvm_intel or kvm_amd (sudo modprobe kvm_intel)." ;;
    esac
}

CLOUD_RESULTS=()   # status|name|detail|fix
_c() { CLOUD_RESULTS+=("$1|$2|$3|${4:-}"); }

# Provider time-sync hint (documentation retrieved 2026-12-20; same text as core::cloud::time_hint).
cloud_time_hint() {
    case "$CLOUD_PROVIDER" in
    aws) echo "AWS: point chrony at the Amazon Time Sync Service: server 169.254.169.123 prefer iburst minpoll 4 maxpoll 4 in chrony.conf (https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/configure-ec2-ntp.html)." ;;
    gcp) echo "GCP: Google recommends its internal NTP server metadata.google.internal as the only time source (https://docs.cloud.google.com/compute/docs/instances/configure-ntp)." ;;
    azure) echo "Azure: use the host clock with chrony: refclock PHC /dev/ptp_hyperv poll 3 dpoll -2 offset 0 stratum 2 and makestep 1.0 -1 (https://learn.microsoft.com/en-us/azure/virtual-machines/linux/time-sync)." ;;
    *) echo "Install and enable chrony (or systemd-timesyncd) so the clock is disciplined: VM migration, TLS and the join tokens depend on it." ;;
    esac
}

cloud_free_gib() {
    local p="$CLOUD_ROOT/var/lib/libvirt/images"
    while [ ! -e "$p" ] && [ "$p" != "/" ] && [ "$p" != "." ]; do p="$(dirname "$p")"; done
    df -Pk "$p" 2>/dev/null | awk 'NR==2 {print int($4/1048576)}'
}

# Detect and run every check. Fills CLOUD_* and CLOUD_RESULTS.
cloud_check() {
    CLOUD_RESULTS=()
    CLOUD_PROVIDER="$(cloud_provider)"
    [ "$CLOUD_PROVIDER" = other ] || cloud_metadata
    local flags="" hyper=0 vt="" kmod=kvm_intel kvm=0 bare=0 n gib
    flags=" $(grep -m1 '^flags' "$CLOUD_ROOT/proc/cpuinfo" 2>/dev/null | cut -d: -f2) "
    [[ "$flags" == *" hypervisor "* ]] && hyper=1
    [[ "$flags" == *" vmx "* ]] && vt=vmx
    [[ "$flags" == *" svm "* ]] && { vt=svm; kmod=kvm_amd; }
    { [ "$hyper" = 0 ] || [[ "$CLOUD_PROVIDER" == aws && "$CLOUD_INSTANCE_TYPE" == *.metal* ]]; } && bare=1
    [ -e "$CLOUD_ROOT/dev/kvm" ] && kvm=1
    CLOUD_VIRTUALIZED=$hyper; CLOUD_BARE_METAL=$bare; CLOUD_KVM_READY=$kvm

    if [ "$CLOUD_PROVIDER" = other ]; then _c PASS provider "not a recognised public cloud"
    else _c PASS provider "$CLOUD_PROVIDER $([ "$bare" = 1 ] && echo '(bare metal)' || echo '(virtual machine)')"; fi
    if [ -n "$CLOUD_META_ERR" ]; then
        _c WARN metadata "provider detected from DMI but the metadata service did not answer: $CLOUD_META_ERR" "Region, zone and instance id will be empty. If the metadata service is disabled or blocked by a firewall this is expected."
    elif [ "$CLOUD_PROVIDER" != other ]; then
        _c PASS metadata "$CLOUD_INSTANCE_ID $CLOUD_INSTANCE_TYPE $CLOUD_ZONE in $CLOUD_REGION"
    fi
    if [ -n "$vt" ]; then _c PASS cpu_virt_flags "$vt exposed"
    else _c FAIL cpu_virt_flags "neither vmx nor svm in /proc/cpuinfo: the CPU virtualization extensions are not visible" "$(cloud_kvm_hint)"; fi
    if [ "$kvm" = 1 ]; then _c PASS dev_kvm "/dev/kvm present"
    elif [ -n "$vt" ]; then _c FAIL dev_kvm "/dev/kvm missing although the CPU exposes virtualization" "Load the module: sudo modprobe $kmod, and check: dmesg | grep -i kvm"
    else _c FAIL dev_kvm "/dev/kvm missing" "$(cloud_kvm_hint)"; fi
    if [ -d "$CLOUD_ROOT/sys/module/kvm" ] && [ -d "$CLOUD_ROOT/sys/module/$kmod" ]; then _c PASS kernel_modules "kvm and $kmod loaded"
    elif [ -n "$vt" ]; then _c WARN kernel_modules "kvm or $kmod not loaded" "sudo modprobe $kmod"
    else _c WARN kernel_modules "kvm modules not loaded (no virtualization flags)"; fi
    local miss=""
    for n in vhost_net tun bridge; do [ -d "$CLOUD_ROOT/sys/module/$n" ] || miss="$miss${miss:+, }$n"; done
    [ -n "$miss" ] && [ "$kvm" = 1 ] && _c WARN net_modules "not loaded: $miss" "They load on demand when libvirt starts a network; only a problem if modprobe is blocked."
    n="$(cat "$CLOUD_ROOT/sys/module/kvm_intel/parameters/nested" "$CLOUD_ROOT/sys/module/kvm_amd/parameters/nested" 2>/dev/null | head -1)"
    if [ -n "$n" ]; then
        if [ "$n" = Y ] || [ "$n" = 1 ]; then _c PASS nested_for_guests "kvm nested=$n: guests of this host can run hypervisors of their own"
        else _c PASS nested_for_guests "kvm nested=$n: guests of this host cannot run hypervisors of their own"; fi
    fi
    [ "$CLOUD_SPOT" = true ] && _c WARN spot "spot / preemptible capacity: the provider can reclaim this machine at short notice" "Do not run the controller or single-copy VMs here; keep HA policies and backups off-instance."
    if [ -e "$CLOUD_ROOT/run/systemd/timesync/synchronized" ]; then _c PASS time_sync "systemd-timesyncd reports the clock synchronized"
    elif [ -e "$CLOUD_ROOT/run/chrony/chronyd.pid" ] || [ -e "$CLOUD_ROOT/run/chronyd.pid" ] || [ -e "$CLOUD_ROOT/var/run/chrony/chronyd.pid" ]; then _c PASS time_sync "chronyd is running (sources: chronyc sources)"
    elif [ -e "$CLOUD_ROOT/run/ntpd.pid" ]; then _c PASS time_sync "ntpd is running"
    else _c WARN time_sync "no running time-sync daemon found" "$(cloud_time_hint)"; fi
    if [ "$CLOUD_PROVIDER" != other ]; then
        local dev m t
        dev="$(awk 'NR>1 && $2=="00000000" {print $1; exit}' "$CLOUD_ROOT/proc/net/route" 2>/dev/null)"
        if [ -n "$dev" ]; then
            m="$(cat "$CLOUD_ROOT/sys/class/net/$dev/mtu" 2>/dev/null)"
            if [[ "$m" =~ ^[0-9]+$ ]]; then
                t=$((m - 80)); [ "$t" -gt 1420 ] && t=1420; [ "$t" -lt 1280 ] && t=1280
                _c PASS network_mtu "$dev MTU $m: machina-wg will use $t$([ "$CLOUD_PROVIDER" = gcp ] && [ "$m" -le 1460 ] && echo " (Google's default VPC MTU is 1460; the overlay shrinks to fit)")"
            fi
            [ -d "$CLOUD_ROOT/sys/class/net/$dev/bridge" ] && _c WARN network_bridge "the default route is on a bridge ($dev)" "Cloud networks forward only the instance's own MAC and IP, so guests bridged onto the VPC get no connectivity. Use libvirt's NAT or routed networks (docs/cloud/networking.md)."
        fi
    fi
    gib="$(cloud_free_gib)"
    if [ -z "$gib" ]; then _c WARN disk "could not read free space"
    elif [ "$gib" -ge 20 ]; then _c PASS disk "$gib GiB free for VM images"
    elif [ "$gib" -ge 5 ]; then _c WARN disk "$gib GiB free for VM images" "Attach a larger data disk and point the storage pool at it."
    else _c FAIL disk "$gib GiB free for VM images" "Attach a data disk (cloud network disks are fine for a single node) and mount it on /var/lib/libvirt/images."; fi
    local r; for r in "${CLOUD_RESULTS[@]}"; do [[ "$r" == FAIL\|* ]] && return 1; done
    return 0
}

cloud_print() {
    local r s name detail fix mark
    for r in "${CLOUD_RESULTS[@]}"; do
        IFS='|' read -r s name detail fix <<<"$r"
        case "$s" in PASS) mark="ok  " ;; WARN) mark="warn" ;; *) mark="FAIL" ;; esac
        printf '[%s] %-18s %s\n' "$mark" "$name" "$detail"
        [ -n "$fix" ] && [ "$s" != PASS ] && printf '       fix: %s\n' "$fix"
    done
}

cloud_json() {
    python3 - "$CLOUD_PROVIDER" "$CLOUD_INSTANCE_ID" "$CLOUD_INSTANCE_TYPE" "$CLOUD_REGION" "$CLOUD_ZONE" "$CLOUD_PUBLIC_IP" \
        "$CLOUD_PRIVATE_IP" "$CLOUD_SPOT" "$CLOUD_META_ERR" "$CLOUD_VIRTUALIZED" "$CLOUD_BARE_METAL" "$CLOUD_KVM_READY" "${CLOUD_RESULTS[@]}" <<'PY'
import json, sys
a = sys.argv[1:]
info = dict(provider=a[0], instance_id=a[1], instance_type=a[2], region=a[3], zone=a[4], public_ip=a[5], private_ip=a[6], spot=a[7] == "true")
if a[8]:
    info["metadata_error"] = a[8]
checks = []
for r in a[12:]:
    s, name, detail, fix = (r.split("|", 3) + [""])[:4]
    c = {"name": name, "status": s.lower(), "detail": detail}
    if fix:
        c["fix"] = fix
    checks.append(c)
print(json.dumps({"provider": a[0], "info": info, "virtualized": a[9] == "1", "bare_metal": a[10] == "1", "kvm_ready": a[11] == "1", "checks": checks}))
PY
}

# machinactl cloud check [--json]   (exit 1 when a check fails)
cloud_main() {
    local sub="${1:-check}"; shift || true
    case "$sub" in
    check)
        local json=0 rc=0
        while [ $# -gt 0 ]; do case "$1" in --json) json=1 ;; *) echo "unknown option: $1" >&2; return 2 ;; esac; shift; done
        cloud_check || rc=1
        if [ "$json" = 1 ]; then cloud_json; else cloud_print; fi
        return $rc ;;
    *) echo "usage: machinactl cloud check [--json]" >&2; return 2 ;;
    esac
}

# Executed directly: behave like `machinactl cloud ...`
if [ "${BASH_SOURCE[0]}" = "$0" ]; then cloud_main "$@"; fi
