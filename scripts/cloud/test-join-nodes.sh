#!/usr/bin/env bash
# Copyright 2026 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0
#
# Tests scripts/cloud/join-nodes.sh with a stub `ssh`: one token per node, the token travels on stdin only (never in an
# argument list), validation of targets, failure reporting. No network.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"; JOIN="$HERE/join-nodes.sh"
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
fail=0; ok() { echo "ok   $1"; }; bad() { echo "FAIL $1"; fail=1; }
mkdir "$T/bin"
cat >"$T/bin/ssh" <<'STUB'
#!/usr/bin/env bash
# records argv; consumes stdin; answers like a controller / node
echo "$*" >>"$STUB_LOG.argv"
args="$*"
in="$(cat 2>/dev/null || true)"
case "$args" in
  *"sudo bash -s"*ProxyJump*|*ProxyJump*"sudo bash -s"*) echo "$in" >>"$STUB_LOG.nodein"; [ -z "${STUB_FAIL_JOIN:-}" ] ;;
  *"sudo bash -s"*) n=$(( $(cat "$STUB_LOG.mints" 2>/dev/null || echo 0) + 1 )); echo $n >"$STUB_LOG.mints"; echo "curl -fsS https://ctl:5094/join | sudo bash -s -- --token SECRET-TOKEN-$n" ;;
  *) exit 0 ;;
esac
STUB
chmod +x "$T/bin/ssh"
export STUB_LOG="$T/log" PATH="$T/bin:$PATH"

out="$("$JOIN" --controller ubuntu@1.2.3.4 --nodes ubuntu@10.0.0.5,ubuntu@10.0.0.6 --wait 5 2>&1)"; rc=$?
[ $rc = 0 ] && ok "joins two nodes" || bad "exit $rc: $out"
[ "$(cat "$T/log.mints")" = 2 ] && ok "one token minted per node" || bad "mints: $(cat "$T/log.mints" 2>/dev/null)"
grep -q "SECRET-TOKEN-1" "$T/log.nodein" && grep -q "SECRET-TOKEN-2" "$T/log.nodein" && ok "tokens delivered on stdin" || bad "tokens not on node stdin"
grep -q "SECRET-TOKEN" "$T/log.argv" && bad "a token appeared in an ssh argument list" || ok "no token in any argument list"
case "$out" in *SECRET-TOKEN*) bad "token printed" ;; *) ok "token not printed" ;; esac
grep -q "ProxyJump=ubuntu@1.2.3.4" "$T/log.argv" && ok "nodes reached through the controller" || bad "no ProxyJump"

"$JOIN" --controller 'a b@c' --nodes x@y --dry-run >/dev/null 2>&1; [ $? = 2 ] && ok "rejects a bad controller target" || bad "bad controller accepted"
"$JOIN" --controller a@b --nodes 'x@y;rm -rf /' --dry-run >/dev/null 2>&1; [ $? = 2 ] && ok "rejects a hostile node target" || bad "hostile node accepted"
"$JOIN" --controller a@b >/dev/null 2>&1; [ $? = 2 ] && ok "requires --nodes" || bad "missing --nodes accepted"

rm -f "$T"/log.*
out="$(STUB_FAIL_JOIN=1 "$JOIN" --controller ubuntu@1.2.3.4 --nodes ubuntu@10.0.0.5 --wait 5 2>&1)"; rc=$?
[ $rc = 1 ] && ok "a failed join exits 1" || bad "failed join exit $rc"
case "$out" in *"join failed"*) ok "failure is reported" ;; *) bad "no failure message" ;; esac
exit $fail
