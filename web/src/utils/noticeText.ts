// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

const TITLES: Record<string, string> = {
  'alert.task_failed': 'A task failed',
  'alert.critical': 'Critical alert',
  'alert.warning': 'Warning',
  'alert.info': 'Notice',
  'soc.alert': 'Security alert',
  'vm.discovered': 'Virtual machine found',
  'vm.removed': 'Virtual machine removed',
  'netpol.evidence': 'Network policy evidence saved',
}

const ACRONYMS = new Set(['vm', 'vms', 'ha', 'drs', 'ip', 'dns', 'iso', 'gpu', 'api', 'ssh', 'tls', 'cpu', 'bmc', 'soc', 'sso', 'rbac'])

/** A notification kind as words: `host.offline` reads "Host offline". */
export function noticeTitle(kind: string): string {
  const known = TITLES[kind]
  if (known) return known
  const parts = kind.split(/[._-]+/).filter(Boolean).map((w, i) => (ACRONYMS.has(w.toLowerCase()) ? w.toUpperCase() : i === 0 ? w[0].toUpperCase() + w.slice(1) : w))
  return parts.length ? parts.join(' ') : 'Notification'
}

/** The best one-line description a payload offers. */
export function noticeDescription(payload: Record<string, unknown>): string | null {
  const text = (k: string) => (typeof payload[k] === 'string' && payload[k] ? (payload[k] as string) : null)
  const said = text('message') ?? text('title') ?? text('summary')
  if (said) return said
  const operation = text('operation')
  const error = text('error')
  if (operation) return error ? `${operation}: ${error}` : operation
  return error
}
