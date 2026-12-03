// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { snapshotDisks } from './snapshotDisks'

describe('snapshotDisks', () => {
  const disks = [{ name: 'vda', snapshot: 'external' }]

  it('sends no per-disk external settings with an internal snapshot', () => {
    expect(snapshotDisks('internal', disks)).toEqual([])
  })

  it('keeps the list otherwise', () => {
    expect(snapshotDisks('external', disks)).toBe(disks)
    expect(snapshotDisks('auto', disks)).toBe(disks)
  })
})
