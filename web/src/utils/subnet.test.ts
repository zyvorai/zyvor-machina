// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { isSubnetPrefix, rebaseAddress } from './subnet'

describe('subnet prefix', () => {
  it('accepts three octets only', () => {
    expect(isSubnetPrefix('10.55.0')).toBe(true)
    expect(isSubnetPrefix('10.55')).toBe(false)
    expect(isSubnetPrefix('10.55.')).toBe(false)
    expect(isSubnetPrefix('10.55.300')).toBe(false)
  })

  it('moves the DHCP range with the subnet', () => {
    expect(rebaseAddress('192.168.100.100', '192.168.100', '10.55.0')).toBe('10.55.0.100')
  })

  it('leaves hand-typed addresses and half-typed prefixes alone', () => {
    expect(rebaseAddress('172.16.0.5', '192.168.100', '10.55.0')).toBe('172.16.0.5')
    expect(rebaseAddress('192.168.100.100', '192.168.100', '10.5')).toBe('192.168.100.100')
  })
})
