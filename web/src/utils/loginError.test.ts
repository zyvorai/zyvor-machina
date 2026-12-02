// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { describeLoginError } from './loginError'

describe('describeLoginError', () => {
  it('explains PAM failures with a next step', () => {
    const out = describeLoginError(new Error('Invalid username or password (You are not signed in)'))
    expect(out).toContain('system account')
    expect(out).toContain('machinactl show-login')
  })
  it('uses directory wording when LDAP is on', () => {
    expect(describeLoginError(new Error('Invalid username or password'), { ldap: true })).toContain('LDAP')
  })
  it('explains throttling', () => {
    expect(describeLoginError(new Error('Request failed (HTTP 429 Too Many Requests)'))).toContain('Wait a minute')
  })
  it('passes other errors through', () => {
    expect(describeLoginError(new Error('Cannot reach the machina API'))).toContain('Cannot reach')
    expect(describeLoginError('')).toBe('Unknown error')
  })
})
