// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { backupTargetProblems, buildBackupTargetConfig, hasBackupTargetProblem } from './backupTarget'

const s3 = { kind: 's3', bucket: 'dr-backups', prefix: '', endpointUrl: '' }

describe('backupTarget', () => {
  it('needs nothing for nfs and local', () => {
    for (const kind of ['nfs', 'local']) {
      const f = { ...s3, kind, bucket: '' }
      expect(hasBackupTargetProblem(f)).toBe(false)
      expect(buildBackupTargetConfig(f)).toEqual({})
    }
  })
  it('requires a valid bucket for s3', () => {
    expect(backupTargetProblems({ ...s3, bucket: '' }).bucket).toBeTruthy()
    expect(backupTargetProblems({ ...s3, bucket: 'UPPER' }).bucket).toBeTruthy()
    expect(backupTargetProblems({ ...s3, bucket: '--x' }).bucket).toBeTruthy()
    expect(backupTargetProblems({ ...s3, bucket: 'ab' }).bucket).toBeTruthy()
    expect(hasBackupTargetProblem(s3)).toBe(false)
  })
  it('validates prefix and endpoint', () => {
    expect(backupTargetProblems({ ...s3, prefix: '--x' }).prefix).toBeTruthy()
    expect(backupTargetProblems({ ...s3, prefix: 'a/../b' }).prefix).toBeTruthy()
    expect(backupTargetProblems({ ...s3, endpointUrl: 'ftp://x' }).endpointUrl).toBeTruthy()
    expect(backupTargetProblems({ ...s3, endpointUrl: '--no-verify-ssl' }).endpointUrl).toBeTruthy()
    expect(backupTargetProblems({ ...s3, endpointUrl: 'https://s3.example:9000' }).endpointUrl).toBeUndefined()
  })
  it('builds the s3 config', () => {
    expect(buildBackupTargetConfig({ ...s3, prefix: '/site-a/', endpointUrl: ' https://s3.example ' })).toEqual({
      bucket: 'dr-backups', prefix: 'site-a', endpoint_url: 'https://s3.example',
    })
    expect(buildBackupTargetConfig(s3)).toEqual({ bucket: 'dr-backups' })
  })
})
