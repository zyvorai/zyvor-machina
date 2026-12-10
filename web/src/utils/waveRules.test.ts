// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { waveNameProblem, waveParallelProblem } from './waveRules'

describe('waveNameProblem', () => {
  it('accepts machina names and an empty box', () => {
    expect(waveNameProblem('q1-web_wave')).toBeNull()
    expect(waveNameProblem('')).toBeNull()
  })
  it('rejects spaces, a leading dash and over-long names', () => {
    expect(waveNameProblem('Q1 web wave')).toMatch(/letters/)
    expect(waveNameProblem('-a')).toMatch(/letters/)
    expect(waveNameProblem('a'.repeat(65))).toMatch(/64/)
  })
})

describe('waveParallelProblem', () => {
  it('accepts 1 to 20', () => {
    expect(waveParallelProblem('1')).toBeNull()
    expect(waveParallelProblem('20')).toBeNull()
  })
  it('rejects empty, zero, fractions and too many', () => {
    for (const v of ['', '0', '2.5', '21', '99', '-1', 'x']) expect(waveParallelProblem(v)).not.toBeNull()
  })
})
