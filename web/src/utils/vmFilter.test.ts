// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import type { VmInfo } from '../api/vm'
import { filterVms, vmStatesPresent } from './vmFilter'

const vm = (name: string, state: string, guest_ip?: string): VmInfo => ({
  name, state, vcpus: 1, memory_mb: 512, guest_ip,
})
const vms = [
  vm('web-1', 'running', '10.0.0.5'),
  vm('web-2', 'shutoff'),
  vm('db-1', 'running', '10.0.1.9'),
  vm('legacy', 'paused'),
]
const tags: Record<string, string[]> = { 'web-1': ['prod'], 'db-1': ['prod', 'Stateful'] }
const tagsOf = (v: VmInfo) => tags[v.name] ?? []
const none = { search: '', state: '', tag: '' }

describe('filterVms', () => {
  it('returns everything with no filters', () => {
    expect(filterVms(vms, none, tagsOf)).toHaveLength(4)
  })
  it('filters by exact state', () => {
    expect(filterVms(vms, { ...none, state: 'running' }, tagsOf).map((v) => v.name)).toEqual(['web-1', 'db-1'])
  })
  it('does not treat a state as a substring', () => {
    expect(filterVms(vms, { ...none, state: 'run' }, tagsOf)).toHaveLength(0)
  })
  it('search matches name, state, guest IP and tag name', () => {
    expect(filterVms(vms, { ...none, search: 'WEB' }, tagsOf)).toHaveLength(2)
    expect(filterVms(vms, { ...none, search: 'paused' }, tagsOf).map((v) => v.name)).toEqual(['legacy'])
    expect(filterVms(vms, { ...none, search: '10.0.1' }, tagsOf).map((v) => v.name)).toEqual(['db-1'])
    expect(filterVms(vms, { ...none, search: 'stateful' }, tagsOf).map((v) => v.name)).toEqual(['db-1'])
  })
  it('combines state, tag and search', () => {
    expect(filterVms(vms, { search: 'db', state: 'running', tag: 'prod' }, tagsOf).map((v) => v.name)).toEqual(['db-1'])
    expect(filterVms(vms, { search: '', state: 'shutoff', tag: 'prod' }, tagsOf)).toHaveLength(0)
  })
  it('tolerates a missing state and whitespace-only search', () => {
    const odd = [{ name: 'x', vcpus: 1, memory_mb: 1 } as unknown as VmInfo]
    expect(filterVms(odd, { ...none, search: '   ' })).toHaveLength(1)
    expect(filterVms(odd, { ...none, state: 'unknown' })).toHaveLength(1)
  })
})

describe('vmStatesPresent', () => {
  it('lists distinct sorted states', () => {
    expect(vmStatesPresent(vms)).toEqual(['paused', 'running', 'shutoff'])
  })
})
