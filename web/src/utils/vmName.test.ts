// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { toVmName, vmNameError, VM_NAME_MAX } from './vmName'

describe('toVmName', () => {
  it('turns spaces and punctuation into single dashes', () => {
    expect(toVmName('Bad Name!')).toBe('bad-name')
    expect(toVmName('web  server  1')).toBe('web-server-1')
  })
  it('drops "." because the server does not accept it', () => {
    expect(toVmName('web.1')).toBe('web-1')
  })
  it('never starts with - or _ and never ends with -', () => {
    expect(toVmName('--db--')).toBe('db')
    expect(toVmName('_cache_')).toBe('cache_')
  })
  it('keeps valid names unchanged', () => {
    expect(toVmName('ubuntu-24-04-pej7')).toBe('ubuntu-24-04-pej7')
    expect(toVmName('a_b-c')).toBe('a_b-c')
  })
  it('caps the length and returns empty when nothing usable is left', () => {
    expect(toVmName('a'.repeat(100))).toHaveLength(VM_NAME_MAX)
    expect(toVmName('!!!')).toBe('')
    expect(toVmName('   ')).toBe('')
  })
})

describe('vmNameError', () => {
  it('accepts what the daemon accepts', () => {
    expect(vmNameError('web.1')).toBe('')
    expect(vmNameError('Web_Server-2')).toBe('')
  })
  it('explains what is wrong', () => {
    expect(vmNameError('')).toMatch(/enter a name/i)
    expect(vmNameError('Bad Name!')).toMatch(/only letters/i)
    expect(vmNameError('a'.repeat(65))).toMatch(/at most 64/i)
  })
})
