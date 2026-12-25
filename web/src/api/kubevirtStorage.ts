// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { apiDeleteJson, apiGet, apiPost } from './client'

const API = '/api/v1/k8s/kubevirt'
const seg = encodeURIComponent

const query = (params: Record<string, string | undefined>) => {
  const q = Object.entries(params)
    .filter(([, v]) => v?.trim())
    .map(([k, v]) => `${k}=${seg(v!.trim())}`)
    .join('&')
  return q ? `?${q}` : ''
}

export type KubevirtImport = { name: string; phase: string; progress: string | null; restarts: number; source: string; message: string }

export type KubevirtDisks = {
  dataVolumes: KubevirtImport[]
  claims: Array<{ name: string; size: string }>
  storageClasses: Array<{ name: string; default: boolean }>
}

export type KubevirtImportRequest = {
  namespace: string
  name: string
  source: 'http' | 'registry' | 'pvc'
  url?: string
  source_namespace?: string
  source_name?: string
  size?: string
  storage_class?: string
  context?: string
}

type ExportLink = { volume: string; format: string; url: string }

export type KubevirtExport = {
  name: string
  source: string
  phase: string
  expires: string | null
  message: string
  internal: ExportLink[]
  external: ExportLink[]
  ca: string | null
}

export type KubevirtVmStorage = {
  disks: Array<{ volume: string; claim: string; storageClass: string | null; expandable: boolean; requested: string | null; capacity: string | null; resizing: boolean }>
  exports: KubevirtExport[]
  exportError: string | null
  memoryDump: { claim: string; phase: string | null; message: string | null; file: string | null } | null
}

export type KubevirtStorageAction =
  | { action: 'expand'; claim: string; size: string }
  | { action: 'export'; claim?: string }
  | { action: 'delete_export'; export: string }
  | { action: 'memory_dump' }
  | { action: 'remove_memory_dump' }

export const getKubevirtDisks = (namespace: string, context?: string) =>
  apiGet<KubevirtDisks>(`${API}/disks${query({ namespace, context })}`)

export const postKubevirtImport = (body: KubevirtImportRequest) => apiPost<{ ok: boolean }>(`${API}/disks`, body)

export const deleteKubevirtImport = (namespace: string, name: string, context?: string) =>
  apiDeleteJson(`${API}/disks/${seg(namespace)}/${seg(name)}${query({ context })}`)

const storageUrl = (namespace: string, name: string) => `${API}/virtualmachines/${seg(namespace)}/${seg(name)}/storage`

export const getKubevirtVmStorage = (namespace: string, name: string, context?: string) =>
  apiGet<KubevirtVmStorage>(`${storageUrl(namespace, name)}${query({ context })}`)

export const postKubevirtStorageAction = (namespace: string, name: string, body: KubevirtStorageAction, context?: string) =>
  apiPost<{ ok: boolean }>(storageUrl(namespace, name), { ...body, context })

export const postKubevirtExportToken = (namespace: string, exportName: string, context?: string) =>
  apiPost<{ token: string; header: string }>(`${API}/exports/${seg(namespace)}/${seg(exportName)}/token${query({ context })}`)
