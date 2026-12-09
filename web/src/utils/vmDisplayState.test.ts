// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { vmDisplayState } from './vmDisplayState'

describe('vmDisplayState', () => {
  it('shows "creating" while the observed state is still unknown', () => {
    expect(vmDisplayState('unknown', 'creating')).toBe('creating')
    expect(vmDisplayState('', 'creating')).toBe('creating')
    expect(vmDisplayState(null, 'creating')).toBe('creating')
  })
  it('keeps a real observed state, whatever the phase', () => {
    expect(vmDisplayState('running', 'creating')).toBe('running')
    expect(vmDisplayState('shutoff', 'stopped')).toBe('shutoff')
  })
  it('stays unknown when there is nothing better to say', () => {
    expect(vmDisplayState('unknown', 'idle')).toBe('unknown')
    expect(vmDisplayState('unknown', '')).toBe('unknown')
    expect(vmDisplayState(undefined, undefined)).toBe('unknown')
  })
})
