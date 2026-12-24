// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useApps } from '../../pages/platform/MissionControl/useApps'
import type { AppRow } from '../../utils/appHealth'

const RING = 100.5
const tone = (s: AppRow['state']) => (s === 'up' ? 'ok' : s === 'degraded' ? 'part' : s === 'down' ? 'bad' : 'off')
const nsOf = (a: AppRow) => a.key.slice(0, a.key.indexOf('/'))

/** The cluster's apps as a picture: one ring each, grouped by namespace, troubled ones first. */
export default function AppHealth() {
  const { apps, system, stale } = useApps()
  if (apps.length === 0) return null
  const bad = apps.filter((a) => a.state === 'down' || a.state === 'degraded').length
  const spaces = [...new Set(apps.map(nsOf))]

  return (
    <section className="clean-card" data-testid="app-health" aria-label="App health">
      <div className="clean-head">
        <h2>{stale ? 'App status unavailable' : bad === 0 ? 'All apps ready.' : `${bad} of ${apps.length} apps not ready.`}</h2>
        {system.total > 0 ? <span className="clean-dim">Cluster services {system.up}/{system.total}</span> : null}
      </div>
      {spaces.map((ns) => (
        <div key={ns} className="app-space">
          <h3 className="clean-dim">{ns}</h3>
          <ul className="app-tiles">
            {apps.filter((a) => nsOf(a) === ns).map((a) => (
              <li key={a.key} className="app-tile" data-tone={stale ? 'off' : tone(a.state)} title={`${a.key}: ${a.ready} of ${a.desired} ready`}>
                <svg viewBox="0 0 40 40" aria-hidden>
                  <circle cx="20" cy="20" r="16" className="app-ring-track" />
                  {a.ready > 0 && a.desired > 0 ? <circle cx="20" cy="20" r="16" className="app-ring-value" strokeDasharray={`${RING * Math.min(1, a.ready / a.desired)} ${RING}`} transform="rotate(-90 20 20)" /> : null}
                </svg>
                <span className="app-name">{a.key.slice(ns.length + 1)}</span>
                <small className="clean-dim">{a.ready}/{a.desired}</small>
              </li>
            ))}
          </ul>
        </div>
      ))}
    </section>
  )
}
