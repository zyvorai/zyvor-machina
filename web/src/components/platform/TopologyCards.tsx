// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { Link } from 'react-router'
import type { TopologyGraph } from '../../api/platform'

/** The cluster as a picture: networks on top, then each host with its uplinks and VMs. */
export default function TopologyCards({ graph }: { graph: TopologyGraph }) {
  const of = (kind: string) => graph.nodes.filter((n) => n.kind === kind)
  const linked = (from: string, label: string) =>
    graph.edges
      .filter((e) => e.from === from && e.label === label)
      .map((e) => graph.nodes.find((n) => n.id === e.to))
      .filter((n): n is TopologyGraph['nodes'][number] => Boolean(n))
  const cluster = of('cluster')[0]
  const segments = of('segment')
  const hosts = of('host')

  return (
    <section aria-label="Cluster graph">
      <div className="nl-topo-root">
        <p className="nl-machine-name">{cluster?.name ?? 'Cluster'}</p>
        {segments.length > 0 && (
          <ul className="nl-chip-row" aria-label="Networks">
            {segments.map((s) => <li key={s.id} className="nl-chip" data-tone="info"><i aria-hidden />{s.name}</li>)}
          </ul>
        )}
      </div>
      <div className="nl-machines nl-topo-hosts" data-single={hosts.length === 1}>
        {hosts.map((h) => {
          const uplinks = linked(h.id, 'uplink')
          const vms = linked(h.id, 'runs')
          return (
            <article key={h.id} className="nl-machine" aria-label={h.name} data-online={h.state !== 'offline'}>
              <div className="nl-machine-head">
                <Link to={`/platform/hosts/${h.id}`} className="nl-machine-name">{h.name}</Link>
                <span className="nl-machine-status" data-tone={h.state === 'online' ? 'ok' : 'warn'}><i aria-hidden />{h.state}</span>
              </div>
              {uplinks.length > 0 && (
                <div className="nl-machine-row">
                  <span className="nl-machine-label">Uplinks</span>
                  <ul className="nl-chip-row nl-machine-chips">
                    {uplinks.map((u) => <li key={u.id} className="nl-chip" data-tone="info"><i aria-hidden />{u.name}</li>)}
                  </ul>
                </div>
              )}
              <div className="nl-machine-row">
                <span className="nl-machine-label">VMs</span>
                {vms.length === 0 ? (
                  <span className="text-sm text-[var(--text-muted)]">None</span>
                ) : (
                  <ul className="nl-chip-row nl-machine-chips">
                    {vms.map((v) => (
                      <li key={v.id} className="nl-chip" data-tone={v.state === 'running' ? 'ok' : 'off'}>
                        <Link to={`/platform/vms/${v.id}`} className="nl-chip-link" title={v.state}><i aria-hidden />{v.name}</Link>
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            </article>
          )
        })}
      </div>
    </section>
  )
}
