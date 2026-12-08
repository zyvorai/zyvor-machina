// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useState } from 'react'
import { Link } from 'react-router'
import { getK8sDeployments, type K8sDeployment } from '../api/k8s'

/** Every deployment as a block in its namespace, coloured by whether its pods are ready. */
export default function K8sAppsPicture({ context, refreshKey }: { context?: string; refreshKey?: unknown }) {
  const [rows, setRows] = useState<K8sDeployment[]>([])
  useEffect(() => {
    let alive = true
    getK8sDeployments(undefined, context)
      .then((r) => { if (alive) setRows(r.items) })
      .catch(() => { if (alive) setRows([]) })
    return () => { alive = false }
  }, [context, refreshKey])
  if (rows.length === 0) return null

  const spaces = new Map<string, K8sDeployment[]>()
  for (const d of rows) {
    const ns = d.metadata.namespace || 'default'
    spaces.set(ns, [...(spaces.get(ns) ?? []), d])
  }
  // Your namespaces first, the cluster's own last.
  const ordered = [...spaces].sort(([a], [b]) => Number(a.startsWith('kube-')) - Number(b.startsWith('kube-')) || a.localeCompare(b))

  return (
    <div className="nl-machines" aria-label="Deployments by namespace">
      {ordered.map(([ns, deployments]) => (
        <article key={ns} className="nl-machine" aria-label={ns}>
          <p className="nl-machine-name">{ns}</p>
          <ul className="nl-chip-row nl-machine-chips mt-3">
            {deployments.map((d) => {
              const desired = d.spec?.replicas ?? 1
              const ready = d.status?.readyReplicas ?? 0
              return (
                <li key={d.metadata.name} className="nl-chip" data-tone={desired === 0 ? 'off' : ready >= desired ? 'ok' : 'warn'}>
                  <Link to="/k8s/workloads" className="nl-chip-link" title={`${ready} of ${desired} ready`}>
                    <i aria-hidden />{d.metadata.name} {ready}/{desired}
                  </Link>
                </li>
              )
            })}
          </ul>
        </article>
      ))}
    </div>
  )
}
