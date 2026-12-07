// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { isRoutineSuccess } from './routineTasks'

describe('routine tasks', () => {
  it('hides only successful upkeep', () => {
    expect(isRoutineSuccess({ operation: 'host.inventory', status: 'completed' })).toBe(true)
    expect(isRoutineSuccess({ operation: 'host.inventory', status: 'failed' })).toBe(false)
    expect(isRoutineSuccess({ operation: 'kubevirt.inventory', status: 'completed' })).toBe(true)
    expect(isRoutineSuccess({ operation: 'vm.create', status: 'completed' })).toBe(false)
  })
})
