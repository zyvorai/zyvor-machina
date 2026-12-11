// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { volumeCreatePayload } from './hostVolume'

describe('volumeCreatePayload', () => {
  it('sends the size under the key the agent reads', () => {
    const p = volumeCreatePayload('default', '  data1 ', '20')
    expect(p).toEqual({ pool: 'default', name: 'data1', capacity_gb: 20 })
    expect(p).not.toHaveProperty('size_gib')
  })
})
