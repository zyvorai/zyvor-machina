// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** What this host has set up, so menus don't offer pages that cannot work. */
export interface NavFacts {
  /** `undefined` means unknown: nothing is hidden on a failed check. */
  containers?: boolean
  atlas?: boolean
  k8sFleet?: boolean
  platform?: boolean
}

/** Paths left out of search and menus because the feature is not set up. */
export function unavailablePaths(f: NavFacts): Set<string> {
  const out = new Set<string>()
  if (f.containers === false) out.add('/containers').add('/containers/pods')
  if (f.atlas === false) out.add('/platform/storage-atlas')
  if (f.k8sFleet === false) out.add('/platform/k8s-clusters')
  return out
}

/**
 * Menus additionally drop what they would offer twice: host-only pages with a platform
 * equivalent, the Virtual Machines link and New VM button already in the bar, and the
 * workloads summary. All stay reachable from search and from related pages.
 */
export function menuHiddenPaths(f: NavFacts): Set<string> {
  const out = unavailablePaths(f)
  if (f.platform) {
    for (const path of ['/vms', '/networks', '/storage', '/create', '/backups', '/platform/vms', '/platform/workloads']) out.add(path)
  }
  return out
}

const PLATFORM_PAGE: Record<string, string> = {
  '/vms': '/platform/vms',
  '/create': '/platform/vm-builder',
  '/networks': '/platform/networks',
  '/storage': '/platform/storage',
  '/backups': '/platform/backups',
}

/** Where a shortcut to a host page should land: the platform's page when there is a platform. */
export function preferredPath(path: string, f: NavFacts): string {
  return (f.platform && PLATFORM_PAGE[path]) || path
}

export function withoutPaths<G extends { sections: { items: { to: string }[] }[] }>(
  groups: G[],
  hidden: Set<string>,
): G[] {
  return groups
    .map((g) => ({
      ...g,
      sections: g.sections
        .map((s) => ({ ...s, items: s.items.filter((i) => !hidden.has(i.to)) }))
        .filter((s) => s.items.length > 0),
    }))
    .filter((g) => g.sections.length > 0)
}
