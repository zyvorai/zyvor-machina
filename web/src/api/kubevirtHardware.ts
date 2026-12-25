// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { apiGet, apiPost } from './client'

export type KubevirtChoice = { name: string; kind: string }

export type KubevirtHardwareInfo = {
  running: boolean
  disks: Array<{ name: string; source: string; hotplug: boolean; phase: string | null }>
  claims: string[]
  storageClasses: string[]
  nics: Array<{ name: string; network: string; removable: boolean; removing: boolean }>
  nicHotplug: boolean
  networks: string[]
  sockets: number
  cores: number
  threads: number
  memory: string | null
  waiting: Array<{ type: string; message?: string }>
  instancetype: string | null
  preference: string | null
  instancetypes: KubevirtChoice[]
  preferences: KubevirtChoice[]
}

export type KubevirtHardwareChange = {
  action: 'add_disk' | 'remove_disk' | 'add_nic' | 'remove_nic' | 'set_cpu_memory' | 'set_instancetype'
  device?: string
  claim?: string
  size_gib?: number
  storage_class?: string
  network?: string
  sockets?: number
  memory_mib?: number
  instancetype?: string
  instancetype_kind?: string
  preference?: string
  preference_kind?: string
}

const hardwareUrl = (namespace: string, name: string) =>
  `/api/v1/k8s/kubevirt/virtualmachines/${encodeURIComponent(namespace)}/${encodeURIComponent(name)}/hardware`

export const getKubevirtHardware = (namespace: string, name: string, context?: string) =>
  apiGet<KubevirtHardwareInfo>(`${hardwareUrl(namespace, name)}${context ? `?context=${encodeURIComponent(context)}` : ''}`)

export const postKubevirtHardware = (namespace: string, name: string, change: KubevirtHardwareChange, context?: string) =>
  apiPost<{ ok: boolean }>(hardwareUrl(namespace, name), { ...change, context })
