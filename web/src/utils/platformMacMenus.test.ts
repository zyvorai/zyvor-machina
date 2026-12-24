// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { flattenMacMenuForTier, macMenuSectionsForTier, menubarProductGroupsForTier } from './platformMacMenus'

describe('menubarProductGroupsForTier', () => {
  it('exposes Zeus-style product menus with full catalogs on normal', () => {
    const groups = menubarProductGroupsForTier('normal')
    const labels = groups.map((g) => g.compact)
    expect(labels).toEqual(expect.arrayContaining(['Workloads', 'Infrastructure', 'Fleet Cloud', 'Operations', 'Security', 'Zyra AI', 'Administration', 'This Host']))
    const flat = groups.flatMap((g) => g.sections.flatMap((s) => s.items))
    expect(flat.length).toBeGreaterThan(40)
    // Virtual Machines is the bar's own link, so it is not repeated inside a menu.
    expect(flat.some((i) => i.to === '/platform/vms')).toBe(false)
    expect(flat.some((i) => i.to === '/vms')).toBe(true)
    expect(flat.some((i) => i.to === '/platform/zeus/security')).toBe(true)
  })

  it('keeps Advanced-only Policy Studio out of normal/power Secure menus', () => {
    const normal = menubarProductGroupsForTier('normal')
    const power = menubarProductGroupsForTier('power')
    const advanced = menubarProductGroupsForTier('advanced')
    const paths = (tier: typeof normal) =>
      tier.flatMap((g) => g.sections.flatMap((s) => s.items.map((i) => i.to)))
    expect(paths(normal)).not.toContain('/platform/zeus/security/policies')
    expect(paths(power)).not.toContain('/platform/zeus/security/policies')
    expect(paths(advanced)).toContain('/platform/zeus/security/policies')
  })

  it('dedupes paths across product menus', () => {
    const groups = menubarProductGroupsForTier('power')
    const paths = groups.flatMap((g) => g.sections.flatMap((s) => s.items.map((i) => i.to)))
    expect(new Set(paths).size).toBe(paths.length)
  })

  it('gives Fleet Cloud, Zyra and the single host their own menus instead of a catch-all', () => {
    const groups = menubarProductGroupsForTier('normal')
    expect(groups.find((g) => g.id === 'more')).toBeUndefined()
    const pathsOf = (id: string) => groups.find((g) => g.id === id)!.sections.flatMap((s) => s.items.map((i) => i.to))
    expect(pathsOf('cloud')).toEqual(expect.arrayContaining(['/fleet-cloud', '/fleet-cloud/instances', '/fleet-cloud/volumes']))
    expect(pathsOf('zyra')).toEqual(expect.arrayContaining(['/platform/zyra', '/platform/zyra/configure', '/platform/ai-providers']))
    expect(pathsOf('host')).toEqual(expect.arrayContaining(['/', '/node', '/logs', '/audit']))
  })

  it('lists the pages that used to be reachable only from hub pages', () => {
    const paths = menubarProductGroupsForTier('normal').flatMap((g) => g.sections.flatMap((s) => s.items.map((i) => i.to)))
    for (const p of ['/platform/ha', '/platform/k8s-clusters', '/platform/desktop-pools', '/platform/backup-replication', '/platform/zyra/incidents', '/platform/marketplace']) {
      expect(paths, p).toContain(p)
    }
  })

  it('puts rarely used administration items under an Advanced section', () => {
    const admin = menubarProductGroupsForTier('advanced').find((g) => g.id === 'admin')!
    const advanced = admin.sections.find((s) => s.label === 'Advanced')!
    expect(advanced.items.map((i) => i.to)).toEqual(expect.arrayContaining(['/platform/enterprise', '/platform/developer']))
    const normalAdvanced = menubarProductGroupsForTier('normal').find((g) => g.id === 'admin')!.sections.find((s) => s.label === 'Advanced')!
    expect(normalAdvanced.items.map((i) => i.to)).not.toContain('/platform/developer')
  })

  it('has no abbreviated bar labels', () => {
    const labels = menubarProductGroupsForTier('normal').map((g) => g.compact)
    for (const old of ['Infra', 'Ops', 'Secure', 'Admin', 'More']) expect(labels).not.toContain(old)
  })
})

describe('macMenuSectionsForTier', () => {
  it('mirrors product group compact labels', () => {
    const sections = macMenuSectionsForTier('normal')
    const labels = sections.map((s) => s.label)
    expect(labels).toContain('Workloads')
    expect(labels).toContain('Infrastructure')
  })

  it('flattenMacMenuForTier matches section item count', () => {
    const sections = macMenuSectionsForTier('power')
    const flat = flattenMacMenuForTier('power')
    expect(flat.length).toBe(sections.flatMap((s) => s.items).length)
  })
})
