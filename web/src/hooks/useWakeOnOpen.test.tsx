// @vitest-environment jsdom
// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { renderHook } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { useWakeOnOpen } from './useWakeOnOpen'

const api = vi.hoisted(() => ({ getSleepPolicy: vi.fn(), wakeVm: vi.fn() }))
vi.mock('../api/nativeVms', () => api)
const toast = vi.hoisted(() => ({ success: vi.fn(), error: vi.fn(), info: vi.fn() }))
vi.mock('../contexts/ToastContext', () => ({ useToastContext: () => toast }))

afterEach(() => { vi.useRealTimers(); vi.clearAllMocks() })

describe('useWakeOnOpen', () => {
  it('wakes a sleeping VM and reports when it is running', async () => {
    vi.useFakeTimers()
    api.getSleepPolicy
      .mockResolvedValueOnce({ desired_state: 'sleeping', observed_state: 'shutoff' })
      .mockResolvedValue({ desired_state: 'running', observed_state: 'running' })
    api.wakeVm.mockResolvedValue({})
    const onWoken = vi.fn()
    renderHook(() => useWakeOnOpen('v1', onWoken))
    await vi.advanceTimersByTimeAsync(3000)
    expect(api.wakeVm).toHaveBeenCalledWith('v1')
    expect(onWoken).toHaveBeenCalledTimes(1)
  })

  it('leaves a VM that is not sleeping alone', async () => {
    api.getSleepPolicy.mockResolvedValue({ desired_state: 'stopped', observed_state: 'shutoff' })
    renderHook(() => useWakeOnOpen('v2'))
    await new Promise((r) => setTimeout(r, 0))
    expect(api.wakeVm).not.toHaveBeenCalled()
  })
})
