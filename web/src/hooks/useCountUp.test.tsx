// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { act, renderHook } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useCountUp } from './useCountUp'

describe('useCountUp', () => {
  let now = 0
  let queue: FrameRequestCallback[] = []
  beforeEach(() => {
    now = 0
    queue = []
    vi.spyOn(performance, 'now').mockImplementation(() => now)
    vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => { queue.push(cb); return queue.length })
    vi.stubGlobal('cancelAnimationFrame', () => undefined)
  })
  afterEach(() => { vi.restoreAllMocks(); vi.unstubAllGlobals() })

  const frame = (at: number) => act(() => { now = at; const q = queue; queue = []; q.forEach((cb) => cb(at)) })

  it('only ever shows whole numbers while counting up, and ends on the target', () => {
    const { result, rerender } = renderHook(({ t }) => useCountUp(t, 600), { initialProps: { t: 0 as number | null } })
    rerender({ t: 10 })
    const seen: number[] = []
    for (const at of [50, 120, 200, 330, 450, 600]) {
      frame(at)
      seen.push(result.current as number)
    }
    expect(seen.every((v) => Number.isInteger(v))).toBe(true)
    expect(result.current).toBe(10)
  })
})
