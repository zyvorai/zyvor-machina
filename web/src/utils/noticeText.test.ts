// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { noticeDescription, noticeTitle } from './noticeText'

describe('notice text', () => {
  it('names known and unknown kinds in words', () => {
    expect(noticeTitle('alert.task_failed')).toBe('A task failed')
    expect(noticeTitle('host.offline')).toBe('Host offline')
    expect(noticeTitle('vm.delete')).toBe('VM delete')
    expect(noticeTitle('ha.failover_started')).toBe('HA failover started')
    expect(noticeTitle('')).toBe('Notification')
  })

  it('describes a failed task by operation and error', () => {
    expect(noticeDescription({ operation: 'host.inventory', error: 'restarted' })).toBe('host.inventory: restarted')
    expect(noticeDescription({ message: 'VM removed', operation: 'x' })).toBe('VM removed')
    expect(noticeDescription({ severity: 'error' })).toBeNull()
  })
})
