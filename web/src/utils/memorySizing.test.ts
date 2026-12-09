// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { memorySizingProblem } from './memorySizing'

describe('memorySizingProblem', () => {
  it('accepts current at or below the maximum', () => {
    expect(memorySizingProblem('4', '4')).toBeNull()
    expect(memorySizingProblem('2', '8')).toBeNull()
    expect(memorySizingProblem(' 2 ', '8')).toBeNull()
  })
  it('rejects current above the maximum', () => {
    expect(memorySizingProblem('8', '4')).toMatch(/higher than the maximum/)
  })
  it('rejects empty, zero, negative, fractional and non-numeric values', () => {
    for (const bad of ['', '0', '-2', '1.5', 'abc', '1e2']) {
      expect(memorySizingProblem(bad, '4')).toMatch(/whole numbers/)
      expect(memorySizingProblem('2', bad)).toMatch(/whole numbers/)
    }
  })
})
