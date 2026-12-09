// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { navGroups, routeLabels, navGroupItems } from './routes'

/** The label registered for a route (route table or nav entry), or null for a path nothing registers. */
function knownLabel(path: string): string | null {
  const base = path.split('?')[0] || '/'
  if (routeLabels[base]) return routeLabels[base]
  for (const group of navGroups) {
    for (const item of navGroupItems(group)) {
      if (item.to.split('?')[0] === base) return item.label
    }
  }
  return null
}

/** Whether a route has a registered label. Detail pages (`/platform/vms/<id>`) and redirect aliases do not. */
export function hasPageLabel(path: string): boolean {
  return knownLabel(path) != null
}

/** Human-readable label for an app route path. */
export function getPageLabel(path: string): string {
  const known = knownLabel(path)
  if (known) return known
  const segments = (path.split('?')[0] || '/').split('/').filter(Boolean)
  return segments[segments.length - 1] || 'Page'
}
