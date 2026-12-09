// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it, vi } from 'vitest'
import { closeRfb } from './closeRfb'

describe('closeRfb', () => {
  it('disconnects a live session', () => {
    const disconnect = vi.fn()
    expect(closeRfb({ disconnect }, false)).toBe(true)
    expect(disconnect).toHaveBeenCalledTimes(1)
  })
  it('leaves a session that already closed alone, so noVNC does not log an error', () => {
    const disconnect = vi.fn()
    expect(closeRfb({ disconnect }, true)).toBe(false)
    expect(disconnect).not.toHaveBeenCalled()
  })
  it('survives a disconnect that throws, and a missing disconnect', () => {
    expect(closeRfb({ disconnect: () => { throw new Error('gone') } }, false)).toBe(true)
    expect(closeRfb({}, false)).toBe(false)
  })
})
