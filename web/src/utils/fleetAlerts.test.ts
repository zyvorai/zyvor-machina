// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { countAlertNotices, fleetAlertCount } from './fleetAlerts'

const soc = (id: string, alert: string) => ({ id, kind: 'soc.alert', payload: { severity: 'high', alert_id: alert } })

describe('fleet alerts', () => {
  it('counts repeated notifications about one alert once', () => {
    expect(countAlertNotices([soc('1', 'a'), soc('2', 'a'), soc('3', 'b')])).toBe(2)
  })

  it('ignores informational notifications', () => {
    expect(countAlertNotices([{ id: '1', kind: 'vm.discovered', payload: { message: 'x' } }])).toBe(0)
  })

  it('adds offline hosts and failed tasks', () => {
    expect(fleetAlertCount(1, 2, [soc('1', 'a')])).toBe(4)
  })
})
