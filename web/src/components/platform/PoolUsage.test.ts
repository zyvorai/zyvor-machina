// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { poolDisks } from './PoolUsage'

const pool = (id: string, backing_id?: string | null) => ({ id, name: id, storage_class: 'silver', used_gib: 1, capacity_gib: 10, backing_id })

describe('poolDisks', () => {
  it('draws pools on one disk together and keeps the rest apart', () => {
    const disks = poolDisks([pool('default', 'fs1'), pool('cloud-init', 'fs1'), pool('nfs'), pool('ceph', null)])
    expect(disks.map((d) => d.map((p) => p.name))).toEqual([['default', 'cloud-init'], ['nfs'], ['ceph']])
  })
})
