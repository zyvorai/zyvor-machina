// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { backupIntervalProblem, backupRetainProblem, poolSizeProblem } from './backupSchedule'

describe('backup schedule and pool size rules', () => {
  it('interval is 1 to 720 whole hours', () => {
    expect(backupIntervalProblem('24')).toBeNull()
    for (const v of ['', '0', '721', '1.5', '-5', '1e1']) expect(backupIntervalProblem(v)).not.toBeNull()
  })
  it('retain is 0 to 1000', () => {
    expect(backupRetainProblem('0')).toBeNull()
    expect(backupRetainProblem('1000')).toBeNull()
    for (const v of ['', '1001', '-1', '2.5']) expect(backupRetainProblem(v)).not.toBeNull()
  })
  it('pool size is 1 to 100', () => {
    expect(poolSizeProblem('100')).toBeNull()
    for (const v of ['', '0', '101', '2.5']) expect(poolSizeProblem(v)).not.toBeNull()
  })
})
