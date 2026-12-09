// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { MAX_INTERVAL_MINUTES, scheduleIntervalProblem } from './scheduleInterval'

describe('scheduleIntervalProblem', () => {
  it('accepts whole minutes from 1 to 30 days', () => {
    for (const v of ['1', '60', ' 90 ', String(MAX_INTERVAL_MINUTES)]) expect(scheduleIntervalProblem(v)).toBeNull()
  })
  it('rejects empty, zero, negative, fractional, non-numeric and too large values', () => {
    for (const v of ['', ' ', '0', '-5', '1.5', 'abc', '1e3', String(MAX_INTERVAL_MINUTES + 1), '99999999999']) {
      expect(scheduleIntervalProblem(v)).toMatch(/whole number of minutes from 1 to 43,200/)
    }
  })
})
