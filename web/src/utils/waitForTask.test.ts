// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it, vi } from 'vitest'
import { isTaskFinished, taskFailureReason, waitForTask } from './waitForTask'

const noSleep = () => Promise.resolve()

describe('waitForTask', () => {
  it('returns once the task completes, after polling through pending and running', async () => {
    const get = vi.fn()
      .mockResolvedValueOnce({ status: 'pending' })
      .mockResolvedValueOnce({ status: 'running' })
      .mockResolvedValueOnce({ status: 'completed' })
    expect((await waitForTask(get, { sleep: noSleep })).status).toBe('completed')
    expect(get).toHaveBeenCalledTimes(3)
  })

  it('also stops on a failed task', async () => {
    const get = vi.fn().mockResolvedValue({ status: 'failed', message: 'disk is busy' })
    expect(await waitForTask(get, { sleep: noSleep })).toEqual({ status: 'failed', message: 'disk is busy' })
  })

  it('keeps going when a lookup throws', async () => {
    const get = vi.fn()
      .mockRejectedValueOnce(new Error('502'))
      .mockResolvedValueOnce({ status: 'completed' })
    expect((await waitForTask(get, { sleep: noSleep })).status).toBe('completed')
  })

  it('gives up with timeout when the task never finishes', async () => {
    const get = vi.fn().mockResolvedValue({ status: 'running' })
    expect((await waitForTask(get, { intervalMs: 1000, timeoutMs: 3000, sleep: noSleep })).status).toBe('timeout')
    expect(get).toHaveBeenCalledTimes(4)
  })

  it('knows the finished statuses', () => {
    expect(isTaskFinished('Completed')).toBe(true)
    expect(isTaskFinished('running')).toBe(false)
    expect(isTaskFinished(undefined)).toBe(false)
  })

  it('keeps just the sentence from an agent error', () => {
    expect(
      taskFailureReason(`code: 'Internal error', message: "Invalid input: Cannot delete external snapshot 'a' while VM 'b' is running. Stop the VM and retry."`),
    ).toBe("Cannot delete external snapshot 'a' while VM 'b' is running. Stop the VM and retry.")
    expect(taskFailureReason('disk is busy')).toBe('disk is busy')
    expect(taskFailureReason(null)).toBe('see the task for details')
  })
})
