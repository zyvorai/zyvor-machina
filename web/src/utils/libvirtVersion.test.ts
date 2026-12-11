// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { formatLibvirtVersion } from './libvirtVersion'

describe('formatLibvirtVersion', () => {
  it('decodes libvirt\'s integer version', () => {
    expect(formatLibvirtVersion('12000000')).toBe('12.0.0')
    expect(formatLibvirtVersion('10002001')).toBe('10.2.1')
    expect(formatLibvirtVersion(9009000)).toBe('9.9.0')
  })
  it('leaves readable or empty values alone', () => {
    expect(formatLibvirtVersion('10.2.1')).toBe('10.2.1')
    expect(formatLibvirtVersion('')).toBe('')
    expect(formatLibvirtVersion(undefined)).toBe('')
  })
})
