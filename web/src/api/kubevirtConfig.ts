// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { apiDelete, apiGet, apiPost } from './client'

const API = '/api/v1/k8s/kubevirt'
const enc = encodeURIComponent
const query = (context?: string) => (context?.trim() ? `?context=${enc(context.trim())}` : '')
const vmUrl = (ns: string, name: string) => `${API}/virtualmachines/${enc(ns)}/${enc(name)}`

export type RunStrategy = 'Always' | 'Halted' | 'Manual' | 'RerunOnFailure'

export type KubevirtConfig = {
  runStrategy: RunStrategy | string
  evictionStrategy: string | null
  nodeSelector: Record<string, string>
  nodes: string[]
  node: string | null
  agentConnected: boolean
  restartRequired: boolean
  cloudInit: boolean
  interfaces: Array<{ network?: string; name?: string; mac?: string; ips: string[]; fromAgent: boolean }>
}

export type KubevirtPool = { name: string; replicas: number; ready: number }

export const getKubevirtConfig = (ns: string, name: string, context?: string) =>
  apiGet<KubevirtConfig>(`${vmUrl(ns, name)}/config${query(context)}`)

export const setKubevirtConfig = (
  ns: string,
  name: string,
  body: { runStrategy?: string; evictionStrategy?: string; nodeSelector?: Record<string, string> },
  context?: string,
) => apiPost<{ ok: boolean }>(`${vmUrl(ns, name)}/config`, { ...body, context })

export const setKubevirtCredentials = (
  ns: string,
  name: string,
  body: { method: 'agent' | 'cloudinit'; user: string; password?: string; sshKeys: string[] },
  context?: string,
) => apiPost<{ ok: boolean }>(`${vmUrl(ns, name)}/credentials`, { ...body, context })

export const getKubevirtPools = (ns: string, context?: string) => apiGet<KubevirtPool[]>(`${API}/pools/${enc(ns)}${query(context)}`)

export const createKubevirtPool = (ns: string, name: string, vm: string, replicas: number, context?: string) =>
  apiPost<{ ok: boolean }>(`${API}/pools/${enc(ns)}`, { name, vm, replicas, context })

export const scaleKubevirtPool = (ns: string, name: string, replicas: number, context?: string) =>
  apiPost<{ ok: boolean }>(`${API}/pools/${enc(ns)}/${enc(name)}`, { replicas, context })

export const deleteKubevirtPool = (ns: string, name: string, context?: string) =>
  apiDelete(`${API}/pools/${enc(ns)}/${enc(name)}${query(context)}`)
