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
 * the Fleet Cloud, day-to-day operations, security, the AI assistant, administration, and the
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

  // The first section of each menu is its headline destinations, shown large and without a label.
  add(buildGroup('workloads', 'Compute', [
    { entries: ['/platform/vms', '/containers', '/platform/k8s-clusters'] },
    { label: 'Create', entries: ['/platform/vm-builder', '/platform/create-advanced', '/platform/templates', '/platform/cloud-init', '/platform/create-iso', '/platform/blueprints'] },
    { label: 'Run', entries: ['/platform/applications', '/k8s/workloads', '/containers/pods', '/platform/desktop-pools'] },
    { label: 'Manage', entries: ['/platform/fleet-snapshots', '/platform/migration', '/platform/migration-waves'] },
  ], tier, covered))

  add(buildGroup('infra', 'Infrastructure', [
    { entries: ['/platform/hosts', '/platform/storage', '/platform/networks'] },
    { label: 'Hardware', entries: ['/platform/enroll', '/platform/datacenter', '/platform/baremetal', '/platform/gpu', '/platform/vgpu'] },
    { label: 'Storage and network', entries: ['/platform/storage-atlas', '/platform/storage-tiers', '/platform/content', '/platform/network-canvas', '/platform/topology'] },
    { label: 'Availability', entries: ['/platform/ha', '/platform/failure-domains', '/platform/placement', '/platform/maintenance', '/platform/upgrade'] },
  ], tier, covered))

  const cloudTree = navGroups.find((g) => g.label === 'Fleet Cloud')
  const cloudPaths = (cloudTree?.sections ?? []).flatMap((sec) => sec.items.map((i) => i.to))
  const cloudSpecs: SectionSpec[] = [
    { entries: ['/fleet-cloud/instances', '/fleet-cloud/volumes', '/fleet-cloud/vpcs'] },
    { label: 'Compute', entries: ['/fleet-cloud', '/fleet-cloud/create', '/fleet-cloud/flavors', '/fleet-cloud/images', '/fleet-cloud/keypairs', '/fleet-cloud/server-groups', '/fleet-cloud/preemptible', '/fleet-cloud/qos'] },
    { label: 'Network and storage', entries: ['/fleet-cloud/networking', '/fleet-cloud/load-balancers', '/fleet-cloud/floating-ips', '/fleet-cloud/security-groups', '/fleet-cloud/topology', '/fleet-cloud/volume-snapshots'] },
    { label: 'Automate', entries: ['/fleet-cloud/heat', '/fleet-cloud/autopilot', '/fleet-cloud/chaos', '/fleet-cloud/identity'] },
  ]
  // A cloud page added to the route tree later still shows up.
  const placed = new Set(cloudSpecs.flatMap((spec) => spec.entries as string[]))
  cloudSpecs.push({ label: 'More', entries: cloudPaths.filter((to) => !placed.has(to)) })
  add(buildGroup('cloud', 'Cloud', cloudPaths.length > 0 ? cloudSpecs : [], tier, covered))

  add(buildGroup('secure', 'Security', [
    { entries: ['/platform/zeus/security', '/platform/zeus/security/firewall', '/platform/soc'] },
    { label: 'Protect', entries: [
      '/platform/zeus/security/policies',
      '/platform/zyra/security/network-policies',
      '/platform/zyra/security/enforcement',
      '/platform/zyra/security/native-bpf',
      '/platform/zeus/security/ports',
      '/platform/zeus/security/services',
    ] },
    { label: 'Investigate', entries: ['/platform/zyra/security/hunt', '/platform/zeus/security/activity', '/platform/zeus/security/compliance', '/platform/zeus/security/connectivity'] },
    { label: 'Environments', entries: ['/platform/zeus/security/k8s', '/platform/zeus/security/cloud'] },
  ], tier, covered))

  add(buildGroup('ops', 'Operations', [
    { entries: ['/platform', '/platform/activity', '/platform/backups'] },
    { label: 'Monitor', entries: [['/platform/mission-control/live', 'Live Wall'], '/platform/observability', '/platform/reports', '/platform/recommendations'] },
    { label: 'Alerts and tasks', entries: ['/platform/notifications', '/platform/alert-rules', '/platform/events', '/platform/tasks', '/platform/scheduled-jobs'] },
    { label: 'Protect', entries: ['/platform/backup-replication'] },
  ], tier, covered))

  add(buildGroup('zyra', 'AI', [
    { entries: ['/platform/zyra', '/platform/zyra/approvals', '/platform/zyra/incidents'] },
    { label: 'Insights', entries: [['/platform/zyra?tab=fleet', 'Fleet'], ['/platform/zyra?tab=services', 'Services'], ['/platform/zyra?tab=security', 'Attack Paths'], ['/platform/zyra?tab=knowledge', 'Knowledge'], '/platform/zyra/rightsizing'] },
    { label: 'Set up', entries: ['/platform/ai-providers', '/platform/zyra/configure', ['/platform/zyra?tab=baremetal', 'Bare Metal Setup']] },
  ], tier, covered))

  const integrations = integrationItems.map((item) => ({ to: item.to, label: item.label }))
  add(buildGroup('admin', 'Administration', [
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
