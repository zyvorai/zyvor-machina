#!/usr/bin/env bash
# Copyright 2026 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0
# Every workflow that checks out guestkit must use the commit machinactl clones (scripts/lib/build-prereqs.sh).
set -euo pipefail
cd "$(dirname "$0")/../.."
pin="$(sed -n 's/^GUESTKIT_PIN="\([0-9a-f]\{40\}\)".*/\1/p' scripts/lib/build-prereqs.sh)"
[[ -n "$pin" ]] || { echo "GUESTKIT_PIN not found in scripts/lib/build-prereqs.sh" >&2; exit 1; }
bad=0
for wf in .github/workflows/*.yml; do
    grep -q 'repository: zyvorai/zyvor-guestkit' "$wf" || continue
    # the first ref: after each guestkit checkout
    while read -r ref; do
        [[ "$ref" == "$pin" ]] || { echo "$wf checks out guestkit $ref, machinactl pins $pin" >&2; bad=1; }
    done < <(awk '/repository: zyvorai\/zyvor-guestkit/ {w=1} w && $1=="ref:" {print $2; w=0}' "$wf")
done
[[ $bad -eq 0 ]] && echo "guestkit pin $pin matches the workflows"
exit $bad
