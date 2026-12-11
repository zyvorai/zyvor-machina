// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { buildResourcePatch, emptyResourceForm, isValidCpuset } from './fluxvmResources'

const form = (o: Partial<typeof emptyResourceForm>) => ({ ...emptyResourceForm, ...o })

describe('buildResourcePatch', () => {
  it('sends only the fields that were filled in, with memory in bytes', () => {
    expect(buildResourcePatch(form({ cpuQuotaPercent: '150', memoryMaxMiB: '512' }))).toEqual({
      patch: { cpu_quota_percent: 150, memory_max_bytes: 512 * 1024 * 1024 },
    })
  })
  it('refuses an empty form', () => {
    expect(buildResourcePatch(emptyResourceForm)).toEqual({ error: 'Fill in at least one limit.' })
    expect(buildResourcePatch(form({ pidsMax: '   ' }))).toHaveProperty('error')
  })
  it('refuses values the server would refuse', () => {
    for (const bad of [
      form({ cpuQuotaPercent: '0' }), form({ cpuQuotaPercent: '1.5' }), form({ cpuQuotaPercent: '-1' }),
      form({ memoryMaxMiB: '0' }), form({ memoryMaxMiB: '63' }), form({ memoryMaxMiB: 'abc' }),
      form({ ioWeight: '0' }), form({ ioWeight: '10001' }),
      form({ pidsMax: '0' }), form({ cpuset: '3-1' }), form({ cpuset: '0-4000000000' }),
    ]) {
      expect(buildResourcePatch(bad), JSON.stringify(bad)).toHaveProperty('error')
    }
    expect(buildResourcePatch(form({ ioWeight: '10000' }))).toHaveProperty('patch')
    expect(buildResourcePatch(form({ memoryMaxMiB: '64' }))).toHaveProperty('patch')
  })
})

describe('isValidCpuset', () => {
  it('accepts the kernel list syntax and rejects the rest', () => {
    for (const ok of ['0', '0-3', '0,2,4', '0-1,4-5']) expect(isValidCpuset(ok), ok).toBe(true)
    for (const bad of ['', '-1', '3-1', 'a', '0,', ',0', '0-', '0 1', '1-2-3']) expect(isValidCpuset(bad), bad).toBe(false)
  })
})
