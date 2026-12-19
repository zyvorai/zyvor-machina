#!/usr/bin/env bash
# Copyright 2026 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0
#
# Flow test for scripts/cloud/qualify.sh with stub virsh/qemu-img/curl/systemctl/machinactl: pass path, a failing
# readiness check, a VM that never gets an address, cleanup in every case, and nothing outside machina-qualify-* touched.
# This does NOT prove anything about a real cloud instance; that is what qualify.sh itself is for.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"; Q="$HERE/qualify.sh"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
fail=0; ok() { echo "ok   $1"; }; bad() { echo "FAIL $1"; fail=1; }
mkdir "$T/bin"; : >"$T/kvm"; echo img >"$T/image"
mk() { printf '#!/usr/bin/env bash\n%s\n' "$2" >"$T/bin/$1"; chmod +x "$T/bin/$1"; }
mk virsh 'echo "virsh $*" >>"$STUB_LOG"
case "$1" in
  net-info) echo "Active: yes" ;;
  define|start|destroy|undefine|snapshot-delete|snapshot-revert) ;;
  snapshot-create-as) echo created ;;
  snapshot-list) [ "${3:-}" = "--name" ] && echo qualify-snap ;;
  domifaddr) [ -z "${STUB_NO_IP:-}" ] && echo " vnet0  52:54:00:aa:bb:cc  ipv4  127.0.0.1/24" ;;
  dumpxml) printf "<domain type=\047kvm\047>\n" ;;
  domblklist) echo " vda  /x/disk.qcow2" ;;
esac; exit 0'
mk qemu-img 'echo "qemu-img $*" >>"$STUB_LOG"; exit 0'
mk curl 'exit 0'
mk systemctl 'case "$1" in is-active) exit 0 ;; cat|list-unit-files) [ "$2" = machina-daemon.service ] && exit 0; exit 1 ;; esac; exit 0'
mk ping 'exit 0'
mk machinactl 'if [ "$1 $2" = "cloud check" ]; then [ -n "${STUB_BAD_READY:-}" ] && { echo "{\"provider\":\"aws\",\"info\":{},\"kvm_ready\":false,\"checks\":[{\"name\":\"dev_kvm\",\"status\":\"fail\",\"detail\":\"missing\",\"fix\":\"enable nested\"}]}"; exit 1; }; echo "{\"provider\":\"aws\",\"info\":{\"instance_type\":\"m8i.xlarge\",\"zone\":\"z\"},\"kvm_ready\":true,\"checks\":[]}"; fi; exit 0'
# curl must also satisfy the health probe grep
mk curl 'echo healthy; exit 0'
export STUB_LOG="$T/log" PATH="$T/bin:$PATH" MACHINA_QUALIFY_NAP=0 MACHINA_QUALIFY_ARCH=x86_64 MACHINA_QUALIFY_KVM_DEV="$T/kvm"
# the script looks for machinactl next to itself first; point it at the stub by hiding the repo one
run() { (cd "$T" && "$Q" --image "$T/image" --skip-machina-backup --out "$T/out" "$@" 2>&1); }

out="$(run)"; rc=$?
[ $rc = 0 ] || { echo "$out" | tail -15; }
if [ $rc = 0 ]; then ok "all checks pass on the happy path"; else bad "happy path exit $rc"; fi
grep -q "^QUALIFIED" <<<"$out" && ok "reports QUALIFIED" || bad "no QUALIFIED line"
[ -s "$T/out/qualify.json" ] && python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); assert d["passed"] and d["failed"]==0' "$T/out/qualify.json" && ok "evidence json written" || bad "evidence json"
grep -q "virsh undefine machina-qualify-" "$T/log" && ok "domain removed" || bad "domain not removed"
grep -E "^virsh (define|start|destroy|undefine)" "$T/log" | grep -v "machina-qualify-\|domain.xml" && bad "touched a domain that is not ours" || ok "only machina-qualify-* domains touched"
ls "$T"/machina-qualify.* >/dev/null 2>&1 && bad "temp dir left behind" || ok "temp dir removed"

rm -f "$T/log"; rm -rf "$T/out"
out="$(STUB_NO_IP=1 run)"; rc=$?
[ $rc = 1 ] && ok "no address -> exit 1" || bad "no-address exit $rc"
grep -q "NOT QUALIFIED" <<<"$out" && ok "reports NOT QUALIFIED" || bad "no NOT QUALIFIED"
grep -q "virsh undefine" "$T/log" && ok "cleanup runs after a failure" || bad "no cleanup after failure"

rm -f "$T/log"; rm -rf "$T/out"
out="$(STUB_BAD_READY=1 run)"; rc=$?
[ $rc = 1 ] && grep -q "enable nested" <<<"$out" && ok "a failing readiness check is shown with its fix" || bad "readiness failure not shown ($rc)"
exit $fail
