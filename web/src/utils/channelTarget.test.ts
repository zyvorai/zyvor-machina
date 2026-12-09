// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { channelTargetProblem } from './channelTarget'

describe('channelTargetProblem', () => {
  it('accepts http(s) URLs for slack and webhook', () => {
    expect(channelTargetProblem('slack', 'https://hooks.example.com/x')).toBeNull()
    expect(channelTargetProblem('webhook', ' http://example.com/hook ')).toBeNull()
  })
  it('rejects text that is not a URL or not http(s)', () => {
    expect(channelTargetProblem('slack', 'hooks.example.com')).toMatch(/full URL/)
    expect(channelTargetProblem('webhook', 'ftp://example.com')).toMatch(/http/)
  })
  it('checks email shape', () => {
    expect(channelTargetProblem('email', 'ops@example.com')).toBeNull()
    expect(channelTargetProblem('email', 'ops@')).toMatch(/email/)
    expect(channelTargetProblem('email', 'a b@example.com')).toMatch(/email/)
  })
  it('does not complain about an empty box', () => {
    expect(channelTargetProblem('email', '  ')).toBeNull()
  })
})
