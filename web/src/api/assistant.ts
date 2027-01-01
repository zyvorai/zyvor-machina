// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { platformFetch } from './platform'

export type ExplainSubject = 'vm' | 'task' | 'alert'

export type AssistantPlan = {
  plan_id: string | null
  reply: string
  steps: Array<{ summary: string }>
  rejected: string[]
  expires_in_secs: number
}

export type AssistantStepResult = { summary: string; ok: boolean; task_ids: string[]; error: string | null }

export type AssistantAdvice = {
  rightsizing: Array<{
    vm_id: string
    name: string
    vcpus: number
    memory_mib: number
    suggested_vcpus: number
    suggested_memory_mib: number
    hours: number
    monthly_delta_usd: number
    reasons: string[]
  }>
  idle: Array<{
    vm_id: string
    name: string
    avg_cpu_percent: number
    peak_cpu_percent: number
    hours_observed: number
    monthly_usd: number
  }>
}

const base = '/api/v1/ai/assistant'
const post = <T,>(path: string, body?: unknown) =>
  platformFetch<T>(`${base}${path}`, { method: 'POST', body: body === undefined ? undefined : JSON.stringify(body) })

export const getAssistantStatus = () => platformFetch<{ configured: boolean }>(`${base}/status`)
export const explainFailure = (subject: ExplainSubject, id: string) =>
  post<{ explanation: string }>('/explain', { subject, id })
export const askAssistant = (text: string) =>
  post<{ answer: string; vms_considered: number; truncated: boolean }>('/ask', { text })
export const planChange = (text: string) => post<AssistantPlan>('/plan', { text })
export const confirmPlan = (id: string) => post<AssistantStepResult[]>(`/plans/${encodeURIComponent(id)}/confirm`)
export const getAssistantAdvice = () => platformFetch<AssistantAdvice>(`${base}/advice`)
