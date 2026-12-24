// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { LEGACY_NAMES, NAV_LABELS, legacyNames, navLabel } from './navLabels'
import { navGroupItems, navGroups, routeLabels } from './routes'
import { PLATFORM_PAGE_LABELS, PLATFORM_SIDEBAR } from './platformNav'
import { contextNavForPath, spotlightEntriesForTier } from './platformNavRegistry'
import { menubarProductGroupsForTier } from './platformMacMenus'
import { getPageLabel } from './pageLabels'
import { isNavGroupOpen, loadNavGroupState, saveNavGroupState } from './navGroupState'

describe('one name per destination', () => {
  it('uses the canonical label in the route table, the nav tree and the window titles', () => {
    for (const [path, label] of Object.entries(NAV_LABELS)) {
      if (path.includes('?')) continue
      if (path in routeLabels) expect(routeLabels[path], `routeLabels ${path}`).toBe(label)
      if (path in PLATFORM_PAGE_LABELS) expect(PLATFORM_PAGE_LABELS[path], `page label ${path}`).toBe(label)
    }
    for (const item of navGroups.flatMap(navGroupItems)) {
      expect(item.label, item.to).toBe(navLabel(item.to, item.label))
    }
    for (const item of PLATFORM_SIDEBAR.flatMap((s) => s.items)) {
      expect(item.label, item.to).toBe(navLabel(item.to, item.label))
    }
  })

  it('shows the same label for a path in every menu, bar and the palette', () => {
    const seen = new Map<string, Set<string>>()
    const note = (to: string, label: string) => {
      if (to.includes('?')) return
      seen.set(to, (seen.get(to) ?? new Set()).add(label))
    }
    for (const g of menubarProductGroupsForTier('advanced')) for (const s of g.sections) for (const i of s.items) note(i.to, i.label)
    for (const e of spotlightEntriesForTier('advanced')) if (e.kind === 'destination') note(e.path, e.label)
    for (const p of ['/platform/infrastructure', '/platform/operations', '/platform/administration', '/platform/workloads', '/platform/zeus/security']) {
      for (const i of contextNavForPath(p, 'advanced')?.items ?? []) note(i.to, i.label)
    }
    const conflicts = [...seen].filter(([, labels]) => labels.size > 1)
    expect(conflicts.map(([to, labels]) => `${to}: ${[...labels].join(' | ')}`)).toEqual([])
  })

  it('never shows a raw path as a menu label', () => {
    for (const tier of ['normal', 'power', 'advanced'] as const) {
      const bad = menubarProductGroupsForTier(tier).flatMap((g) => g.sections.flatMap((s) => s.items)).filter((i) => i.label.startsWith('/'))
      expect(bad.map((i) => i.to)).toEqual([])
    }
  })

  it('gives the browser title and the palette the same name as the menu', () => {
    expect(getPageLabel('/platform/maintenance')).toBe('Software Updates')
    expect(getPageLabel('/platform/events')).toBe('Event Log')
    expect(getPageLabel('/platform/blueprints')).toBe('Blueprints')
  })

  it('no longer has two names for one path inside a hub', () => {
    const labelsFor = (to: string) => new Set(menubarProductGroupsForTier('advanced').flatMap((g) => g.sections.flatMap((s) => s.items)).filter((i) => i.to === to).map((i) => i.label))
    expect([...labelsFor('/platform/reports')]).toEqual(['Reports'])
    expect([...labelsFor('/platform/maintenance')]).toEqual(['Software Updates'])
  })

  it('keeps old names searchable', () => {
    expect(legacyNames('/platform/vms')).toContain('Finder')
    expect(legacyNames('/platform/maintenance')).toEqual(expect.arrayContaining(['Upgrades', 'Maintenance']))
    expect(legacyNames('/platform/soc')).toContain('SOC')
    expect(legacyNames('/platform/nothing')).toEqual([])
    for (const [to, names] of Object.entries(LEGACY_NAMES)) {
      expect(names.length, to).toBeGreaterThan(0)
    }
  })

  it('carries old names on spotlight entries so search finds them', () => {
    const entries = spotlightEntriesForTier('advanced')
    const maintenance = entries.find((e) => e.path === '/platform/maintenance')
    expect(maintenance?.label).toBe('Software Updates')
    expect(maintenance?.aliases).toContain('Upgrades')
  })

  it('does not apply a page label to a tab of that page', () => {
    expect(navLabel('/platform/zyra?tab=fleet', 'Fleet AI')).toBe('Fleet AI')
    expect(navLabel('/platform/zyra?tab=nothing', 'x')).toBe('x')
    expect(navLabel('/platform/zyra', 'x')).toBe('Zyra Assistant')
  })
})

describe('remembered menu groups', () => {
  beforeEach(() => {
    const store = new Map<string, string>()
    vi.stubGlobal('localStorage', {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => void store.set(k, v),
      removeItem: (k: string) => void store.delete(k),
      clear: () => store.clear(),
    })
  })

  it('defaults to open only for the group holding the current page', () => {
    expect(isNavGroupOpen({}, 'ops', true)).toBe(true)
    expect(isNavGroupOpen({}, 'ops', false)).toBe(false)
  })

  it('remembers an explicit choice over the default, and survives bad storage', () => {
    saveNavGroupState({ ops: false, infra: true })
    const state = loadNavGroupState()
    expect(isNavGroupOpen(state, 'ops', true)).toBe(false)
    expect(isNavGroupOpen(state, 'infra', false)).toBe(true)
    localStorage.setItem('machina.nav.groups', '[1,2')
    expect(loadNavGroupState()).toEqual({})
    localStorage.setItem('machina.nav.groups', JSON.stringify({ a: 'yes', b: true }))
    expect(loadNavGroupState()).toEqual({ b: true })
  })
})
