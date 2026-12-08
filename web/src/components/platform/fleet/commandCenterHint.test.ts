// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { commandCenterHint } from './commandCenterHint'

describe('commandCenterHint', () => {
  it('only calls a running machine reachable', () => {
    expect(commandCenterHint('running', 90, '10.0.0.5')).toMatch(/reachable/)
    for (const state of ['shutoff', 'shut off', 'paused', 'crashed']) {
      expect(commandCenterHint(state, 90, '10.0.0.5')).not.toMatch(/reachable|ready/)
    }
  })

  it('keeps the low health and missing IP advice', () => {
    expect(commandCenterHint('running', 40, '10.0.0.5')).toMatch(/Health score is low/)
    expect(commandCenterHint('running', null, null)).toMatch(/No guest IP/)
  })
})
