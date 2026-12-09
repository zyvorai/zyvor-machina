// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { alertCooldownProblem, alertThresholdProblem } from './alertRule'

describe('alertThresholdProblem', () => {
  it('accepts a number from 0 up', () => {
    expect(alertThresholdProblem('85', 'cpu_percent')).toBeNull()
    expect(alertThresholdProblem('0', 'host_offline')).toBeNull()
    expect(alertThresholdProblem('2.5', 'failed_task_burst')).toBeNull()
  })
  it('refuses empty, negative and non-numeric values', () => {
    expect(alertThresholdProblem('', 'cpu_percent')).not.toBeNull()
    expect(alertThresholdProblem('  ', 'cpu_percent')).not.toBeNull()
    expect(alertThresholdProblem('-5', 'cpu_percent')).not.toBeNull()
    expect(alertThresholdProblem('abc', 'cpu_percent')).not.toBeNull()
    expect(alertThresholdProblem('Infinity', 'cpu_percent')).not.toBeNull()
  })
  it('caps percentage metrics at 100 but not counts', () => {
    expect(alertThresholdProblem('101', 'mem_percent')).not.toBeNull()
    expect(alertThresholdProblem('100', 'storage_pool_percent')).toBeNull()
    expect(alertThresholdProblem('500', 'failed_task_burst')).toBeNull()
  })
})

describe('alertCooldownProblem', () => {
  it('accepts whole minutes from 1', () => {
    expect(alertCooldownProblem('1')).toBeNull()
    expect(alertCooldownProblem('30')).toBeNull()
  })
  it('refuses empty, zero, fractional and negative values', () => {
    for (const v of ['', '0', '1.5', '-3', 'x']) expect(alertCooldownProblem(v)).not.toBeNull()
  })
})
