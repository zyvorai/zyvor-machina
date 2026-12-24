// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import type { ReactNode } from 'react'
import type { PlatformDesktopTier } from './platformDesktopTier'
import type { PlatformNavItem, PlatformNavSection } from './platformNav'
import { navGroups, navGroupItems } from './routes'
import { navLabel } from './navLabels'

type MacMenuNavItem = { to: string; label: string }

type MenubarProductSection = {
  label?: string
  items: MacMenuNavItem[]
}

/** A top-level menu in the bar (Workloads, Infrastructure, …). */
export type MenubarProductGroup = {
  id: string
  /** Label on the bar and in the mobile sheet. */
  compact: string
  sections: MenubarProductSection[]
}

/** True Advanced-only routes — still gated in the menubar on Normal/Power. */
const MENUBAR_ADVANCED_ONLY_PREFIXES = [
  '/platform/developer',
  '/platform/zeus/security/policies',
]

function pathKey(to: string): string {
  return to.split('?')[0] || to
}

function isMenubarPathAllowed(path: string, tier: PlatformDesktopTier): boolean {
  if (tier === 'advanced') return true
  return !MENUBAR_ADVANCED_ONLY_PREFIXES.some((p) => path === p || path.startsWith(`${p}/`))
}

/** Labels for destinations that exist in the route tree; tab destinations carry their own. */
const LABEL_INDEX: Map<string, string> = (() => {
  const map = new Map<string, string>()
  for (const group of navGroups) for (const item of navGroupItems(group)) map.set(item.to, item.label)
  return map
})()

/** A menu entry: the destination, plus a label only for destinations the route tree does not name. */
type Entry = string | [to: string, label: string]

function takeEntries(entries: Entry[], tier: PlatformDesktopTier, covered: Set<string>): MacMenuNavItem[] {
  const next: MacMenuNavItem[] = []
  for (const entry of entries) {
    const [to, own] = typeof entry === 'string' ? [entry, undefined] : entry
    if (!isMenubarPathAllowed(pathKey(to), tier)) continue
    if (covered.has(to)) continue
    covered.add(to)
    next.push({ to, label: navLabel(to, own ?? LABEL_INDEX.get(to) ?? to) })
  }
  return next
}

type SectionSpec = { label?: string; entries: Entry[] }

function buildGroup(
  id: string,
  title: string,
  specs: SectionSpec[],
  tier: PlatformDesktopTier,
  covered: Set<string>,
  extra: MenubarProductSection[] = [],
): MenubarProductGroup | null {
  const sections: MenubarProductSection[] = []
  for (const spec of specs) {
    const items = takeEntries(spec.entries, tier, covered)
    if (items.length > 0) sections.push({ label: spec.label, items })
  }
  sections.push(...extra)
  return sections.length > 0 ? { id, compact: title, sections } : null
}

/**
 * The top-bar menus, grouped by what an operator is doing: running workloads, managing hardware,
 * the Fleet Cloud, day-to-day operations, security, the Zyra assistant, administration, and the
 * single host this daemon runs on. A destination appears once. Tier only hides the Advanced-only
 * routes; every other page is listed so none depends on a hub page to be found.
 */
export function menubarProductGroupsForTier(
  tier: PlatformDesktopTier,
  integrationItems: PlatformNavItem[] = [],
): MenubarProductGroup[] {
  const covered = new Set<string>()
  const groups: MenubarProductGroup[] = []
  const add = (g: MenubarProductGroup | null) => { if (g) groups.push(g) }

  add(buildGroup('workloads', 'Workloads', [
    { entries: ['/platform/applications', '/k8s/workloads', '/platform/k8s-clusters', '/containers', '/containers/pods', '/platform/desktop-pools'] },
    { label: 'Create and reuse', entries: ['/platform/vm-builder', '/platform/create-advanced', '/platform/templates', '/platform/blueprints', '/platform/fleet-snapshots'] },
  ], tier, covered))

  add(buildGroup('infra', 'Infrastructure', [
    { entries: ['/platform/infrastructure'] },
    { label: 'Compute', entries: ['/platform/hosts', '/platform/enroll', '/platform/datacenter', '/platform/gpu', '/platform/vgpu', '/platform/baremetal'] },
    { label: 'Storage', entries: ['/platform/storage', '/platform/storage-atlas', '/platform/storage-tiers', '/platform/content', '/platform/create-iso'] },
    { label: 'Network', entries: ['/platform/networks', '/platform/network-canvas'] },
    { label: 'Images and setup', entries: ['/platform/cloud-init'] },
  ], tier, covered))

  const cloud = navGroups.find((g) => g.label === 'Fleet Cloud')
  add(buildGroup(
    'cloud',
    'Fleet Cloud',
    (cloud ? (cloud.sections ?? []) : []).map((sec) => ({ label: sec.label, entries: sec.items.map((i) => i.to) })),
    tier,
    covered,
  ))

  add(buildGroup('ops', 'Operations', [
    { entries: ['/platform/operations'] },
    { label: 'Monitor', entries: ['/platform/activity', '/platform/observability', '/platform/topology', '/platform/reports', '/platform/recommendations'] },
    { label: 'Alerts and tasks', entries: ['/platform/notifications', '/platform/alert-rules', '/platform/tasks', '/platform/scheduled-jobs', '/platform/events'] },
    { label: 'Protect and maintain', entries: ['/platform/backups', '/platform/backup-replication', '/platform/placement', '/platform/ha', '/platform/failure-domains', '/platform/maintenance', '/platform/upgrade'] },
    { label: 'Move', entries: ['/platform/migration', '/platform/migration-waves'] },
  ], tier, covered))

  add(buildGroup('secure', 'Security', [
    { entries: ['/platform/zeus/security', '/platform/soc'] },
    { label: 'Firewall', entries: [
      '/platform/zeus/security/firewall',
      '/platform/zeus/security/ports',
      '/platform/zeus/security/services',
      '/platform/zeus/security/activity',
      '/platform/zeus/security/compliance',
      '/platform/zeus/security/k8s',
      '/platform/zeus/security/cloud',
      '/platform/zeus/security/connectivity',
      '/platform/zeus/security/policies',
    ] },
    { label: 'Threat protection', entries: [
      '/platform/zyra/security/hunt',
      '/platform/zyra/security/enforcement',
      '/platform/zyra/security/native-bpf',
      '/platform/zyra/security/network-policies',
    ] },
  ], tier, covered))

  add(buildGroup('zyra', 'Zyra AI', [
    { entries: ['/platform/zyra', ['/platform/zyra?tab=fleet', 'Fleet AI'], ['/platform/zyra?tab=services', 'Service Insights'], ['/platform/zyra?tab=security', 'Attack Paths'], ['/platform/zyra?tab=knowledge', 'Knowledge'], ['/platform/zyra?tab=baremetal', 'Bare Metal Setup']] },
    { label: 'Act on findings', entries: ['/platform/zyra/incidents', '/platform/zyra/approvals', '/platform/zyra/rightsizing'] },
    { label: 'Set up', entries: ['/platform/zyra/configure', '/platform/ai-providers'] },
  ], tier, covered))

  const integrations = integrationItems.map((item) => ({ to: item.to, label: item.label }))
  add(buildGroup('admin', 'Administration', [
    { entries: ['/platform/administration'] },
    { label: 'Access', entries: ['/platform/users', '/platform/projects', '/platform/policy', '/platform/api-keys'] },
    { label: 'Settings and connections', entries: ['/platform/settings', ['/platform/settings?section=integrations', 'Integrations'], '/platform/webhooks'] },
    { label: 'Advanced', entries: ['/platform/enterprise', '/platform/developer', '/platform/marketplace', '/platform/support'] },
  ], tier, covered, (() => {
    const items = takeEntries(integrations.map((i) => [i.to, i.label] as Entry), tier, covered)
    return items.length > 0 ? [{ label: 'Connected platforms', items }] : []
  })()))

  add(buildGroup('host', 'This Host', [
    { entries: ['/', '/node', '/events', '/system-check', '/capabilities', '/devices', '/services'] },
    { label: 'Virtual machines and containers', entries: ['/vms', '/create', '/import', '/sprites', '/k8s'] },
    { label: 'Storage and network', entries: ['/storage', '/disk-images', '/snapshots', '/backups', '/secrets', '/networks', '/nwfilters', '/host-networking'] },
    { label: 'Logs and access', entries: ['/jobs', '/logs', '/audit', '/admin/sessions', '/host-ssh', '/settings', '/api-docs'] },
  ], tier, covered))

  return groups
}

/** Flat sections derived from product menus (Spotlight / legacy callers). */
export function macMenuSectionsForTier(
  tier: PlatformDesktopTier,
  integrationItems: PlatformNavItem[] = [],
): PlatformNavSection[] {
  return menubarProductGroupsForTier(tier, integrationItems).map((group) => ({
    label: group.compact,
    items: group.sections.flatMap((section) =>
      section.items.map((item) => ({
        to: item.to,
        label: item.label,
        icon: null as ReactNode,
        subsection: section.label,
      })),
    ),
  }))
}

export function flattenMacMenuForTier(
  tier: PlatformDesktopTier,
  integrationItems: PlatformNavItem[] = [],
): MacMenuNavItem[] {
  return menubarProductGroupsForTier(tier, integrationItems).flatMap((group) =>
    group.sections.flatMap((section) => section.items),
  )
}
