// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { beforeEach, describe, expect, it } from 'vitest'
import { getRecentPages, recordRecentPage } from './recentPages'

describe('recent pages', () => {
  beforeEach(() => localStorage.clear())

  it('lists registered pages, newest first, once each', () => {
    recordRecentPage('/platform/networks')
    recordRecentPage('/platform/notifications')
    recordRecentPage('/platform/networks')
    expect(getRecentPages()).toEqual(['/platform/networks', '/platform/notifications'])
  })

  it('does not record a VM detail page, which would show a raw id and outlive the VM', () => {
    recordRecentPage('/platform/vms/75f300e2-bbf5-418a-9a53-a806ee974398')
    recordRecentPage('/vms/web-01')
    expect(getRecentPages()).toEqual([])
  })

  it('does not record a redirect alias such as /platform/alerts', () => {
    recordRecentPage('/platform/alerts')
    expect(getRecentPages()).toEqual([])
  })

  it('drops entries saved before this rule when reading', () => {
    localStorage.setItem(
      'machina-recent-pages',
      JSON.stringify(['/platform/vms/75f300e2-bbf5-418a-9a53-a806ee974398', '/platform/alerts', '/platform/ha']),
    )
    expect(getRecentPages()).toEqual(['/platform/ha'])
  })
})
