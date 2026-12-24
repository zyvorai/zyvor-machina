#!/usr/bin/env bash
# Copyright 2026 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0
#
# Redraw the README, docs and site screenshots from the invented fleet in
# web/e2e/sampleFleet.ts. No server or password is used.
# Needs Node, Google Chrome and cwebp.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/machina-screens.XXXXXX")
config="$root/web/pw.capture.config.ts"
trap 'rm -f "$config"; rm -rf "${tmp:?}" "$root/web/test-results"' EXIT

cat > "$config" <<'TS'
import base from './playwright.config'
import { devices } from '@playwright/test'
export default { ...base, projects: [{ name: 'chrome', use: { ...devices['Desktop Chrome'], channel: 'chrome' } }] }
TS

(cd "$root/web" && npm run build >/dev/null &&
  CAPTURE_SCREENS_DIR="$tmp" npx playwright test -c pw.capture.config.ts capture-screens --reporter=line)

for page in dashboard create fleet-cloud zyra native-ebpf security; do
  cp "$tmp/$page-dark.png" "$root/assets/ux/machina-$page-dark.png"
done
for page in dashboard fleet-cloud zyra native-ebpf vms; do
  cp "$tmp/$page-light.png" "$root/assets/ux/machina-$page.png"
done
cp "$tmp/ha-light.png" "$root/assets/ux/machina-fleet.png"

# site name : captured page. Only the variants the site already has are rewritten.
for pair in hero-img:dashboard vms:vms fleet-cloud:fleet-cloud zyra:zyra ebpf:native-ebpf; do
  for theme in light dark; do
    for width in 1200 1800; do
      out="$root/site/assets/img/${pair%%:*}-$theme-$width.webp"
      if [ -e "$out" ]; then
        cwebp -quiet -q 82 -resize "$width" 0 "$tmp/${pair##*:}-$theme.png" -o "$out"
      fi
    done
  done
done
echo "Screenshots updated in assets/ux and site/assets/img."
