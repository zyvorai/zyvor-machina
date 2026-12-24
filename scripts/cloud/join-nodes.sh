#!/usr/bin/env bash
# Copyright 2026 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0
#
# Join cloud nodes to the controller created by deploy/terraform/cloud/*.
#
#   scripts/cloud/join-nodes.sh --controller USER@HOST --nodes USER@IP[,USER@IP...] [--ssh-key FILE] [--wait SECONDS] [--dry-run]
#
# Why this is a script and not Terraform: a join token put in user-data, instance metadata or Terraform state sits there in
# clear for as long as those exist. Here one single-use token (1 hour lifetime) is minted per node on the controller over
# SSH and sent to the node over SSH on stdin: it never touches a disk on this machine, a Terraform state, user-data, a
# process argument list, or this script's output. Nodes are reached through the controller (ProxyJump), so they need no
# public address.
#
# Re-running joins again (the controller issues the node a new token and certificate); remove a node first with
# `machinactl host remove NAME` if you want it gone instead.
set -euo pipefail

CONTROLLER="" NODES="" KEY="" WAIT=600 DRY=0
while [ $# -gt 0 ]; do
    case "$1" in
        --controller) CONTROLLER="${2:-}"; shift 2 ;;
        --nodes) NODES="${2:-}"; shift 2 ;;
        --ssh-key) KEY="${2:-}"; shift 2 ;;
        --wait) WAIT="${2:-}"; shift 2 ;;
        --dry-run) DRY=1; shift ;;
        -h|--help) sed -n '4,17p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
done
[ -n "$CONTROLLER" ] && [ -n "$NODES" ] || { echo "need --controller and --nodes (see --help)" >&2; exit 2; }
valid_target() { [[ "$1" =~ ^[A-Za-z0-9._-]+@[A-Za-z0-9._:-]+$ ]]; }
valid_target "$CONTROLLER" || { echo "--controller must look like user@host" >&2; exit 2; }
IFS=',' read -r -a NODE_LIST <<<"$NODES"
for n in "${NODE_LIST[@]}"; do valid_target "$n" || { echo "bad node target: $n (want user@ip)" >&2; exit 2; }; done

HERE="$(cd "$(dirname "$0")" && pwd)"
MINT="$HERE/../../deploy/ansible/roles/agent/files/mint-join-command.sh"
[ -f "$MINT" ] || { echo "cannot find $MINT (run from a repository checkout)" >&2; exit 1; }

SSH_BASE=(ssh -o BatchMode=yes -o StrictHostKeyChecking=accept-new -o ConnectTimeout=10)
[ -z "$KEY" ] || SSH_BASE+=(-i "$KEY")
ctl() { "${SSH_BASE[@]}" "$CONTROLLER" "$@"; }
node() { local t="$1"; shift; "${SSH_BASE[@]}" -o "ProxyJump=$CONTROLLER" "$t" "$@"; }

if [ "$DRY" = 1 ]; then
    echo "would wait up to ${WAIT}s for the controller's first boot to finish on $CONTROLLER"
    for n in "${NODE_LIST[@]}"; do echo "would mint a single-use join token on the controller and run the join on $n (via $CONTROLLER)"; done
    exit 0
fi

echo "waiting for the controller to finish its first boot (up to ${WAIT}s)..."
deadline=$((SECONDS + WAIT))
until ctl 'test -f /var/lib/machina-bootstrap-done && curl -fs http://127.0.0.1:5093/api/v1/health >/dev/null' </dev/null 2>/dev/null; do
    [ $SECONDS -lt $deadline ] || { echo "controller not ready; look at: ssh $CONTROLLER sudo tail -50 /var/log/machina-bootstrap.log" >&2; exit 1; }
    sleep 10
done
echo "controller is up."

rc=0
for n in "${NODE_LIST[@]}"; do
    echo "== $n"
    # the node must have finished its own first boot (packages, kvm probe)
    until node "$n" 'test -f /var/lib/machina-bootstrap-done' </dev/null 2>/dev/null; do
        [ $SECONDS -lt $deadline ] || { echo "$n: first boot not finished" >&2; rc=1; continue 2; }
        sleep 5
    done
    if node "$n" 'test ! -e /dev/kvm' </dev/null 2>/dev/null; then
        echo "$n: WARNING /dev/kvm is missing: nested virtualization is not enabled for this instance. Join will install but VMs cannot start. Run machinactl cloud check on the node." >&2
    fi
    # one token per node; held only in this shell variable
    cmd="$(ctl 'sudo bash -s' <"$MINT")" || { echo "$n: could not mint a join token" >&2; rc=1; continue; }
    [ "$cmd" != NO_JOIN_COMMAND ] || { echo "the controller has no join listener (MACHINA_CONTROLLER_TLS_ADDR); its first boot did not finish" >&2; exit 1; }
    case "$cmd" in *$'\n'*) echo "$n: unexpected multi-line join command" >&2; rc=1; continue ;; esac
    # stdin, not argv: not visible in any process list
    if printf '%s\n' "$cmd" | node "$n" 'sudo bash -s' >"${TMPDIR:-/tmp}/machina-join-$$.log" 2>&1; then
        echo "$n: joined"
    else
        echo "$n: join failed; last lines of its output:" >&2; tail -15 "${TMPDIR:-/tmp}/machina-join-$$.log" | sed 's/--token[= ][^ ]*/--token <redacted>/g' >&2; rc=1
    fi
    rm -f "${TMPDIR:-/tmp}/machina-join-$$.log"; cmd=""
done
echo
echo "check: ssh $CONTROLLER sudo machinactl host list"
exit $rc
