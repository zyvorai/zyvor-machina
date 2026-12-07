// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

type Deployment = {
  metadata: { name?: string; namespace?: string }
  spec?: { replicas?: number }
  status?: { readyReplicas?: number }
}

export type AppRow = { key: string; ready: number; desired: number; state: 'up' | 'degraded' | 'down' | 'stopped' }

/** Split deployments into your apps and the cluster's own services. */
export function appHealth(deployments: Deployment[]) {
  const apps: AppRow[] = []
  const system = { up: 0, total: 0 }
  for (const d of deployments) {
    const ns = d.metadata.namespace || 'default'
    const desired = d.spec?.replicas ?? 1
    const ready = d.status?.readyReplicas ?? 0
    const state = desired === 0 ? 'stopped' : ready >= desired ? 'up' : ready > 0 ? 'degraded' : 'down'
    if (ns === 'kube-system') {
      system.total += 1
      if (state === 'up') system.up += 1
      continue
    }
    apps.push({ key: `${ns}/${d.metadata.name ?? ''}`, ready, desired, state })
  }
  // Problems first.
  apps.sort((a, b) => Number(a.state === 'up') - Number(b.state === 'up') || a.key.localeCompare(b.key))
  return { apps, system }
}
