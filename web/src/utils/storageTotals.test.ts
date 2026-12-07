// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { storageTotals } from './storageTotals'

describe('storageTotals', () => {
  it('counts a shared filesystem once and unknown ones separately', () => {
    const shared = { capacity_gib: 915, used_gib: 114, backing_id: 'h:1' }
    const own = { capacity_gib: 100, used_gib: 10 }
    expect(storageTotals([shared, { ...shared }, own, { ...own, backing_id: null }])).toEqual({ capacity: 1115, used: 134 })
  })
})
