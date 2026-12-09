// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/**
 * Backup destination config. The controller only reads `config_json` for S3 targets
 * (bucket, prefix, endpoint_url); NFS and local targets use the host backup directory and
 * ignore it. Credentials are not stored: the controller host's AWS CLI environment is used.
 */
export interface BackupTargetFields {
  kind: string
  bucket: string
  prefix: string
  endpointUrl: string
}

export interface BackupTargetProblems {
  bucket?: string
  prefix?: string
  endpointUrl?: string
}

export function backupTargetProblems(f: BackupTargetFields): BackupTargetProblems {
  const out: BackupTargetProblems = {}
  if (f.kind !== 's3') return out
  const bucket = f.bucket.trim()
  if (!bucket) out.bucket = 'Bucket is required for an S3 destination.'
  else if (
    bucket.length < 3 || bucket.length > 63 ||
    !/^[a-z0-9.-]+$/.test(bucket) || /^[-.]|[-.]$/.test(bucket)
  ) {
    out.bucket = 'Bucket must be 3-63 characters: lowercase letters, digits, "-" and ".", not starting or ending with "-" or ".".'
  }
  const prefix = f.prefix.trim().replace(/^\/+|\/+$/g, '')
  if (prefix && (
    prefix.length > 1024 || prefix.startsWith('-') ||
    !/^[\x21-\x7e ]+$/.test(prefix) || prefix.split('/').includes('..')
  )) {
    out.prefix = 'Prefix must be printable ASCII, not start with "-", and contain no ".." segment.'
  }
  const endpoint = f.endpointUrl.trim()
  if (endpoint) {
    const rest = endpoint.replace(/^https?:\/\//, '')
    if (rest === endpoint || !rest || rest.length > 255 || !/^[A-Za-z0-9\-.:/_[\]]+$/.test(rest)) {
      out.endpointUrl = 'Endpoint must be an http:// or https:// URL.'
    }
  }
  return out
}

export function hasBackupTargetProblem(f: BackupTargetFields): boolean {
  return Object.keys(backupTargetProblems(f)).length > 0
}

/** `config_json` for the create call; empty for kinds that ignore it. */
export function buildBackupTargetConfig(f: BackupTargetFields): Record<string, unknown> {
  if (f.kind !== 's3') return {}
  const cfg: Record<string, unknown> = { bucket: f.bucket.trim() }
  const prefix = f.prefix.trim().replace(/^\/+|\/+$/g, '')
  if (prefix) cfg.prefix = prefix
  const endpoint = f.endpointUrl.trim()
  if (endpoint) cfg.endpoint_url = endpoint
  return cfg
}
