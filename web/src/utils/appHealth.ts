// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

type Deployment = {
  metadata: { name?: string; namespace?: string }
  spec?: { replicas?: number }
  status?: { readyReplicas?: number }
}

export type AppRow = { key: string; ready: number; desired: number; state: 'up' | 'degraded' | 'down' | 'stopped' }

/** What is wrong with the apps, in words; scaled-to-zero is deliberate and not a problem. */
export function appProblems({ apps, system, stale }: ReturnType<typeof appHealth> & { stale: boolean }): string[] {
  if (stale) return apps.length + system.total > 0 ? ['App status unavailable'] : []
  const bad = apps.filter((a) => a.state === 'down' || a.state === 'degraded')
  const out: string[] = []
  if (bad.length === 1) out.push(`${bad[0].key} is ${bad[0].state === 'down' ? 'down' : 'only partly ready'}`)
  else if (bad.length > 1) out.push(`${bad.length} apps not ready`)
  if (system.failing > 0) out.push(`${system.failing} cluster service${system.failing === 1 ? '' : 's'} not ready`)
  return out
}

/** Split deployments into your apps and the cluster's own services. */
export function appHealth(deployments: Deployment[]) {
  const apps: AppRow[] = []
  const system = { up: 0, total: 0, failing: 0 }
  for (const d of deployments) {
    const ns = d.metadata.namespace || 'default'
    const desired = d.spec?.replicas ?? 1
    const ready = d.status?.readyReplicas ?? 0
    const state = desired === 0 ? 'stopped' : ready >= desired ? 'up' : ready > 0 ? 'degraded' : 'down'
    if (ns === 'kube-system') {
      system.total += 1
      if (state === 'up') system.up += 1
      if (state === 'down' || state === 'degraded') system.failing += 1
      continue
    }
    apps.push({ key: `${ns}/${d.metadata.name ?? ''}`, ready, desired, state })
  }
  // Problems first.
  apps.sort((a, b) => Number(a.state === 'up') - Number(b.state === 'up') || a.key.localeCompare(b.key))
  return { apps, system }
}
