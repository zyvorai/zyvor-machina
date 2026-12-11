// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

export type MachineFinderLens =
  | 'grid'
  | 'gallery'
  | 'table'
  | 'topology'
  | 'timeline'
  | 'heatmap'
  | 'migration'

export type MachineFinderOverlay =
  | 'default'
  | 'health'
  | 'backup'
  | 'network'
  | 'security'
  | 'gpu'
  | 'cost'
  | 'migration'

export const CLIENT_ONLY_FOLDERS = new Set(['guest-gaps', 'guest_agent_missing'])

export const SOURCE_LABELS: Record<string, string> = {
  libvirt: 'Libvirt',
  kubevirt: 'KubeVirt',
  vmware: 'VMware',
  vsphere: 'VMware',
  proxmox: 'Proxmox',
  fluxvm: 'FluxVM',
  discovered: 'Discovered',
}

/** Display name for an inventory source ("fluxvm" -> "FluxVM"; unknown sources are capitalised). */
export function sourceLabel(source?: string | null): string {
  const key = (source ?? 'libvirt').toLowerCase()
  return SOURCE_LABELS[key] ?? key.charAt(0).toUpperCase() + key.slice(1)
}
