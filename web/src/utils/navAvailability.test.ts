// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { menuHiddenPaths, unavailablePaths, withoutPaths } from './navAvailability'

describe('nav availability', () => {
  it('hides nothing while unknown', () => {
    expect(menuHiddenPaths({}).size).toBe(0)
  })

  it('hides features that are switched off', () => {
    const hidden = unavailablePaths({ containers: false, atlas: false, k8sFleet: true, platform: true })
    expect([...hidden].sort()).toEqual(['/containers', '/containers/pods', '/platform/storage-atlas'])
  })

  it('keeps host pages in search but not in menus when the platform is there', () => {
    expect(unavailablePaths({ platform: true }).has('/vms')).toBe(false)
    expect(menuHiddenPaths({ platform: true }).has('/vms')).toBe(true)
    expect(menuHiddenPaths({ platform: false }).has('/vms')).toBe(false)
  })

  it('drops emptied sections and groups', () => {
    const groups = [
      { id: 'a', sections: [{ items: [{ to: '/vms' }] }] },
      { id: 'b', sections: [{ items: [{ to: '/vms' }, { to: '/create' }] }] },
    ]
    const out = withoutPaths(groups, new Set(['/vms']))
    expect(out.map((g) => g.id)).toEqual(['b'])
    expect(out[0].sections[0].items).toEqual([{ to: '/create' }])
  })
})
