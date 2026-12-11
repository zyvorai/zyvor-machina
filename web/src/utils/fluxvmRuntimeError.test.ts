// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { fluxvmRuntimeError } from './fluxvmRuntimeError'

describe('fluxvmRuntimeError', () => {
  it('explains the hibernated refusal instead of echoing the raw FluxVM error', () => {
    const raw = new Error(
      'fluxvm-api /v1/vms/c4a51674/start-from-snapshot: HTTP 400: cannot start c4a51674 from a snapshot while it is hibernated; discard the hibernation first',
    )
    const m = fluxvmRuntimeError(raw)
    expect(m).toContain('hibernated')
    expect(m).toContain('Discard saved state')
    expect(m).not.toContain('c4a51674')
  })
  it('passes other errors through', () => {
    expect(fluxvmRuntimeError(new Error('boom'))).toContain('boom')
  })
})
