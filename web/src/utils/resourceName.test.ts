// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { dirPathProblem, resourceNameProblem, vlanProblem } from './resourceName'

describe('resourceNameProblem', () => {
  it('accepts what the server accepts', () => {
    for (const n of ['web-01', 'My_VM', 'db.prod', 'a', 'x'.repeat(64), 'ubuntu24']) expect(resourceNameProblem(n)).toBeNull()
  })
  it('waits on an empty name instead of flagging it', () => {
    expect(resourceNameProblem('')).toBeNull()
    expect(resourceNameProblem('   ')).toBeNull()
  })
  it('rejects spaces and other characters', () => {
    expect(resourceNameProblem('My_VM Test')).toMatch(/not allowed/)
    expect(resourceNameProblem('a/b')).toMatch(/not allowed/)
    expect(resourceNameProblem('vm;rm')).toMatch(/not allowed/)
  })
  it('rejects a leading hyphen or dot, and a name over 64 bytes', () => {
    expect(resourceNameProblem('-web')).toMatch(/cannot start/)
    expect(resourceNameProblem('.web')).toMatch(/cannot start/)
    expect(resourceNameProblem('x'.repeat(65))).toMatch(/too long/)
  })
})

describe('vlanProblem', () => {
  it('accepts nothing or 1 to 4094', () => {
    for (const v of ['', ' ', '1', '100', '4094']) expect(vlanProblem(v)).toBeNull()
  })
  it('rejects everything else', () => {
    for (const v of ['0', '4095', '99999', '-3', '1.5', 'abc', '1e3']) expect(vlanProblem(v)).not.toBeNull()
  })
})

describe('dirPathProblem', () => {
  it('accepts an absolute path, and waits on an empty one', () => {
    for (const v of ['', '/var/lib/libvirt/images', '/srv/pool-1/']) expect(dirPathProblem(v)).toBeNull()
  })
  it('rejects a relative path and any ".." segment', () => {
    expect(dirPathProblem('images')).toMatch(/absolute/)
    expect(dirPathProblem('./images')).toMatch(/absolute/)
    expect(dirPathProblem('/var/../etc')).toMatch(/\.\./)
  })
})
