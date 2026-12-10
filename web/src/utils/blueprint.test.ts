// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { blueprintProblem, needsRunConfirm, parseActions } from './blueprint'

describe('blueprint', () => {
  it('parses actions', () => {
    expect(parseActions(' start, ,backup ')).toEqual(['start', 'backup'])
  })
  it('accepts valid input', () => {
    expect(blueprintProblem('Nightly', ['start', 'stop', 'backup'])).toBeNull()
  })
  it('rejects empty name, empty actions and unknown or wrong-case actions', () => {
    expect(blueprintProblem('  ', ['start'])).not.toBeNull()
    expect(blueprintProblem('x', [])).not.toBeNull()
    expect(blueprintProblem('x', ['Backup'])).toMatch(/Backup/)
    expect(blueprintProblem('x', ['start', 'reboot'])).toMatch(/reboot/)
  })
  it('confirms only for stop or backup', () => {
    expect(needsRunConfirm(['start'])).toBe(false)
    expect(needsRunConfirm(['start', 'stop'])).toBe(true)
    expect(needsRunConfirm(['backup'])).toBe(true)
  })
})
