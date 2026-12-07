// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useState } from 'react'
import { Link } from 'react-router'
import { getK8sDeployments, type K8sDeployment } from '../../../api/k8s'
import { appHealth } from '../../../utils/appHealth'

const REFRESH_MS = 30_000

/** The apps this cluster runs and whether they are up. Absent when there is no cluster. */
export default function MissionControlApps() {
  const [rows, setRows] = useState<K8sDeployment[] | null>(null)
  const [stale, setStale] = useState(false)

  useEffect(() => {
    let alive = true
    const load = () =>
      getK8sDeployments()
        .then((r) => { if (alive) { setRows(r.items); setStale(false) } })
        .catch(() => { if (alive) setStale(true) })
    void load()
    const timer = window.setInterval(load, REFRESH_MS)
    return () => { alive = false; window.clearInterval(timer) }
  }, [])

  const { apps, system } = appHealth(rows ?? [])
  if (apps.length === 0 && system.total === 0) return null
  const down = apps.filter((a) => a.state !== 'up').length

  return (
    <section className="apple-section apple-section--tight" aria-label="Apps" data-testid="mission-control-apps">
      <p className="apple-eyebrow">Apps</p>
      <h2 className="apple-display apple-display--sm">
        {stale ? 'Status unknown' : down > 0 ? `${down} not fully running` : 'All apps running'}
      </h2>
      <ul className="nl-chip-row" aria-label="App status">
        {apps.map((a) => (
          <li key={a.key} className="nl-chip" data-tone={a.state === 'up' ? 'ok' : 'warn'}>
            <i aria-hidden />{a.key} {a.ready}/{a.desired}
          </li>
        ))}
        {system.total > 0 && (
          <li className="nl-chip" data-tone={system.up === system.total ? 'ok' : 'warn'}>
            <i aria-hidden />cluster services {system.up}/{system.total}
          </li>
        )}
      </ul>
      <div className="apple-cta-row">
        <Link to="/k8s/workloads" className="apple-text-link">Kubernetes Workloads <span aria-hidden>›</span></Link>
      </div>
    </section>
  )
}
