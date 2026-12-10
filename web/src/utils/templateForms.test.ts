// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { templatePublishProblem, vmNameProblem } from './templateForms'

describe('vmNameProblem', () => {
  it('accepts machina names', () => expect(vmNameProblem('app-01')).toBeNull())
  it('rejects empty, spaces, dots and long names', () => {
    for (const v of ['', ' ', 'web 01', 'web.01', '-web', 'a'.repeat(65)]) expect(vmNameProblem(v)).not.toBeNull()
  })
})

describe('templatePublishProblem', () => {
  it('accepts a complete form', () => {
    expect(templatePublishProblem('ubuntu-24.04', '1.0.0', '/var/lib/libvirt/images/a.qcow2')).toBeNull()
  })
  it('rejects empty name, bad characters, empty version and relative disk', () => {
    expect(templatePublishProblem('', '1', '/a')).toMatch(/name/)
    expect(templatePublishProblem('a b', '1', '/a')).toMatch(/name/)
    expect(templatePublishProblem('a', ' ', '/a')).toMatch(/version/)
    expect(templatePublishProblem('a', '1', 'a.qcow2')).toMatch(/absolute/)
  })
})

import { cloudUserProblem, pluginPublishProblem } from './templateForms'

describe('pluginPublishProblem', () => {
  it('accepts a complete plugin', () => expect(pluginPublishProblem('my-plugin', 'My Plugin', '1.0.0', 'Zyvor')).toBeNull())
  it('rejects bad slugs and empty fields', () => {
    expect(pluginPublishProblem('my.plugin', 'n', '1', 'a')).toMatch(/slug/)
    expect(pluginPublishProblem('', 'n', '1', 'a')).toMatch(/slug/)
    expect(pluginPublishProblem('p', '', '1', 'a')).toMatch(/name/)
    expect(pluginPublishProblem('p', 'n', '', 'a')).toMatch(/version/)
    expect(pluginPublishProblem('p', 'n', '1', ' ')).toMatch(/author/)
  })
})

describe('cloudUserProblem', () => {
  it('needs a user only when a password or key is given', () => {
    expect(cloudUserProblem('', '', '')).toBeNull()
    expect(cloudUserProblem('', 'secret', '')).not.toBeNull()
    expect(cloudUserProblem('', '', 'ssh-ed25519 AAAA')).not.toBeNull()
    expect(cloudUserProblem('admin', 'secret', '')).toBeNull()
  })
})
