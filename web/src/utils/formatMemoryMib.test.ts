// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { formatMemoryMib } from './vmHardwareSummary'

describe('formatMemoryMib', () => {
  it('shows MiB below 1 GiB (a 128 MiB VM used to read "0 GiB")', () => {
    expect(formatMemoryMib(128)).toBe('128 MiB')
    expect(formatMemoryMib(1023)).toBe('1023 MiB')
  })
  it('shows whole GiB when it divides evenly and one decimal otherwise', () => {
    expect(formatMemoryMib(1024)).toBe('1 GiB')
    expect(formatMemoryMib(8192)).toBe('8 GiB')
    expect(formatMemoryMib(1536)).toBe('1.5 GiB')
  })
})
