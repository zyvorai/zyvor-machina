// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { navGroupItems, navGroups, routeLabelFor, routeLabels } from './routes'

const items = navGroups.flatMap((g) => navGroupItems(g))

describe('navGroups', () => {
  it('has no duplicate destinations within a group', () => {
    for (const g of navGroups) {
      const tos = navGroupItems(g).map((i) => i.to)
      expect(tos.filter((t, i) => tos.indexOf(t) !== i), g.label).toEqual([])
    }
  })

  it('gives every nav path a breadcrumb label', () => {
    const missing = items.map((i) => i.to.split('?')[0]).filter((p) => !(p in routeLabels))
    expect([...new Set(missing)]).toEqual([])
  })

  it('does not reuse an icon for two items in the same section', () => {
    for (const g of navGroups) {
      for (const s of g.sections ?? [{ label: '', items: g.items }]) {
        const icons = s.items.map((i) => (i.icon as { type?: unknown }).type)
        expect(icons.filter((n, i) => icons.indexOf(n) !== i), `${g.label}/${s.label}`).toEqual([])
      }
    }
  })

  it('keeps previously orphaned platform pages reachable', () => {
    const tos = new Set(items.map((i) => i.to))
    for (const p of ['/platform/launchpad', '/platform/support', '/platform/alert-rules', '/platform/scheduled-jobs', '/platform/hosts/finder']) {
      expect(tos.has(p), p).toBe(true)
    }
  })
})

describe('routeLabelFor', () => {
  it('finds exact, trailing-id and mid-path-id routes', () => {
    expect(routeLabelFor('/vms')).toBe('Host Virtual Machines')
    expect(routeLabelFor('/platform/vms')).toBe('Virtual Machines')
    expect(routeLabelFor('/fleet-cloud/volumes/vol-1')).toBe('Volume')
    expect(routeLabelFor('/vms/web-1/console')).toBe('Console')
    expect(routeLabelFor('/vms/web-1/rdp')).toBe('Remote Desktop')
    expect(routeLabelFor('/fleet-cloud/instances/i-1/interfaces')).toBe('Instance Interfaces')
    expect(routeLabelFor('/fleet-cloud/heat/a/b')).toBe('Heat Stack')
    expect(routeLabelFor('/ssh/host-1')).toBe('SSH')
  })
  it('returns undefined for an unknown path', () => {
    expect(routeLabelFor('/nope/at/all')).toBeUndefined()
  })
})

