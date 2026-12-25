// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { platformFetch } from './platform'

export interface UndoEntry {
  id: string
  action: string
  summary: string
  created_at: string
  used_at: string | null
  undoable: boolean
  discards_data: boolean
  reason: string | null
}

export interface DiagnosisCause {
  severity: 'critical' | 'warning'
  title: string
  explanation: string
  fix: string
  evidence: string[]
}

export interface Diagnosis {
  verdict: 'problem' | 'healthy' | 'unknown'
  headline: string
  causes: DiagnosisCause[]
  checked: string[]
  missing: string[]
}

const vm = (id: string) => `/api/v1/vms/${encodeURIComponent(id)}`

export const listUndo = (id: string) => platformFetch<UndoEntry[]>(`${vm(id)}/undo`)

export const undoChange = (id: string, entry: string) =>
  platformFetch<{ task_id: string }>(`${vm(id)}/undo/${encodeURIComponent(entry)}`, { method: 'POST' })

export const diagnoseVm = (id: string) => platformFetch<Diagnosis>(`${vm(id)}/why-unhealthy`, { method: 'POST' })
