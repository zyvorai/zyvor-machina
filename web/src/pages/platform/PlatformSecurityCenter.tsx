// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import RingGauge from '../../components/kit/RingGauge'
import { useCallback, useEffect, useState } from 'react'
import { Link } from 'react-router'
import { AlertTriangle, Radar, Shield, Activity, Search, Lock } from 'lucide-react'
import PlatformPageChrome, { PlatformBackLink, PlatformRefreshButton } from '../../components/platform/PlatformPageChrome'
import { AppleDestinationList } from '../../components/platform/apple/AppleStoryKit'
import {
  MacGlassPanel,
} from '../../components/platform/mac/PlatformMacUi'
import PlatformEmptyState from '../../components/platform/PlatformEmptyState'
import SecurityTimelinePanel from '../../components/platform/SecurityTimelinePanel'
import {
  getFleetSecurityTimeline,
  getFleetSensors,
  getFleetThreatSummary,
  getFabricHealth,
  getZeusSecurityGraph,
  getZeusSecuritySensors,
  getZeusSecurityStatus,
  nlSecuritySearch,
  syncSecurityAlerts,
  type FleetSensorRow,
  type FleetThreatSummary,
  type FabricHealth,
  type SecurityEvent,
  type SecurityGraph,
  type ZeusSecurityStatus,
} from '../../api/zeusSecurity'
import { getFirewallOverview } from '../../api/zeusFirewall'
import EbpfActionMenu from '../../components/platform/EbpfActionMenu'
import { formatUserError } from '../../utils/apiError'
import { riskTone, statusBadgeClasses, statusPillClasses, statusToneClass, hubLinkClasses } from '../../utils/semanticColors'
import { useToastContext } from '../../contexts/ToastContext'

const SECURITY_DESTINATIONS = [
  { to: '/platform/zeus/security/firewall', title: 'Firewall', subtitle: 'Host firewall profiles, ports, lockdown', icon: <Shield className="w-5 h-5" /> },
  { to: '/platform/soc', title: 'SOC', subtitle: 'Security operations center and alert triage', icon: <Radar className="w-5 h-5" /> },
  { to: '/platform/ai/security/hunt', title: 'Threat hunting', subtitle: 'Interactive hunt workspace', icon: <Search className="w-5 h-5" /> },
  { to: '/platform/ai/security/enforcement', title: 'Runtime enforcement', subtitle: 'Fleet eBPF deny / allow rules', icon: <Lock className="w-5 h-5" /> },
  { to: '/platform/ai/security/native-bpf', title: 'Native eBPF', subtitle: 'Flows, live events, captures and QoS on this host', icon: <Radar className="w-5 h-5" /> },
  { to: '/platform/zeus/security/activity', title: 'Firewall activity', subtitle: 'Blocked and allowed connections', icon: <Activity className="w-5 h-5" /> },
  { to: '/platform/zeus/security/ports', title: 'Open ports', subtitle: 'Exposure scanner with process metadata', icon: <AlertTriangle className="w-5 h-5" /> },
]

function SecurityGraphViz({ graph }: { graph: SecurityGraph | null }) {
  if (!graph?.nodes?.length) {
    return <p className="text-sm text-[var(--text-muted)]">Security graph will populate when hosts and users are enrolled.</p>
  }
  return (
    <ul className="divide-y divide-[var(--apple-hairline)]">
      {graph.nodes.slice(0, 12).map((n) => (
        <li
          key={n.id}
          className={`flex items-center justify-between gap-3 py-2.5 text-sm ${
            n.risk === 'high' ? statusToneClass('error') : 'text-[var(--text-primary)]'
          }`}
        >
          <div className="min-w-0">
            <p className="font-medium truncate">{n.label}</p>
            <p className="text-xs text-[var(--text-muted)]">{n.kind}{n.risk ? ` · ${n.risk} risk` : ''}</p>
          </div>
        </li>
      ))}
    </ul>
  )
}

export default function PlatformSecurityCenter() {
  const toast = useToastContext()
  const [status, setStatus] = useState<ZeusSecurityStatus | null>(null)
  const [threat, setThreat] = useState<FleetThreatSummary | null>(null)
  const [graph, setGraph] = useState<SecurityGraph | null>(null)
  const [sensorCount, setSensorCount] = useState(0)
  const [sensorMatrix, setSensorMatrix] = useState<FleetSensorRow[]>([])
  const [sensorRegistry, setSensorRegistry] = useState<Array<Record<string, unknown>>>([])
  const [timeline, setTimeline] = useState<SecurityEvent[]>([])
  const [fabricHealth, setFabricHealth] = useState<FabricHealth | null>(null)
  const [nlQuery, setNlQuery] = useState('')
  const [nlResults, setNlResults] = useState<string | null>(null)
  const [nlLlm, setNlLlm] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  // The score counts eBPF events only, so firewall risk is shown beside it.
  const [firewallCritical, setFirewallCritical] = useState(0)

  const load = useCallback(async () => {
    setError(null)
    setLoading(true)
    try {
      const [st, th, gr, fleetSensors, sensorReg, tl, health] = await Promise.all([
        getZeusSecurityStatus(),
        getFleetThreatSummary(),
        getZeusSecurityGraph(),
        getFleetSensors(),
        getZeusSecuritySensors().catch(() => ({ sensors: [] as Array<Record<string, unknown>> })),
        getFleetSecurityTimeline(24),
        getFabricHealth(),
      ])
      setStatus(st)
      setThreat(th)
      setGraph(gr)
      setSensorCount(fleetSensors.sensors?.length ?? fleetSensors.matrix?.length ?? 0)
      setSensorMatrix(fleetSensors.matrix ?? [])
      setSensorRegistry(sensorReg.sensors ?? [])
      setTimeline(tl.events ?? [])
      setFabricHealth(health)
    } catch (e: unknown) {
      setError(formatUserError(e))
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => { void load() }, [load])
  useEffect(() => {
    let alive = true
    getFirewallOverview()
      .then((o) => { if (alive) setFirewallCritical(o.critical_count ?? 0) })
      .catch(() => {})
    return () => { alive = false }
  }, [])

  const runNlSearch = () => {
    if (!nlQuery.trim()) return
    void nlSecuritySearch(nlQuery.trim())
      .then((r) => {
        const hits = (r.results as { results?: unknown[] })?.results ?? []
        const count = r.hit_count ?? hits.length
        setNlResults(`${count} result(s) for "${r.search_query}"${r.llm_powered ? ' · AI translated' : ''}`)
        setNlLlm(Boolean(r.llm_powered))
      })
      .catch((e: unknown) => toast.error(formatUserError(e)))
  }

  const score = threat?.fleet_threat_score ?? 0
  const critical = threat?.critical_events ?? []
  const unhealthySensors = sensorMatrix.filter((r) => r.sensor_status !== 'healthy' && r.host_state === 'online')

  return (
    <PlatformPageChrome
      eyebrow="Platform"
      error={error}
      onErrorRetry={() => void load()}
      contentLoading={loading && !threat}
      title="Security Center"
      subtitle={<span className="text-[var(--text-muted)]">Threats, sensors and firewall posture across the platform.</span>}
      className="apple-page--hero hub-page sec-page"
      icon={<Shield className="w-6 h-6 text-[var(--text-muted)]" />}
      actions={<PlatformRefreshButton onClick={() => void load()} />}
      contentClassName="space-y-4"
    >
      {threat && (
        <section className="nl-machine nl-score" aria-label="Security score">
          <RingGauge score size={132} label="Score" value={score} />
          <div className="min-w-0">
            <h2 className="nl-machine-name">Security score {Math.round(score)}</h2>
            <p className="nl-usage-text">
              {critical.length === 0 ? 'No critical events.' : `${critical.length} critical event${critical.length === 1 ? '' : 's'}.`}
              {' '}{sensorCount} sensor{sensorCount === 1 ? '' : 's'} · {threat.firewall_targets} firewall target{threat.firewall_targets === 1 ? '' : 's'}
            </p>
            {firewallCritical > 0 && (
              <p className="nl-usage-text">
                <Link to="/platform/zeus/security/firewall" className={`underline ${statusToneClass('error')}`}>
                  {firewallCritical} machine{firewallCritical === 1 ? '' : 's'} at critical firewall risk ›
                </Link>
              </p>
            )}
            {status && (
              <span className={statusPillClasses(status.fabric_reachable ? 'ok' : 'warn')}>
                {status.fabric_reachable ? 'Fabric online' : 'Fabric unreachable'}
              </span>
            )}
          </div>
        </section>
      )}

      {status && !status.fabric_reachable && (
        <PlatformEmptyState
          title="machina-bpfd unreachable"
          subtitle={status.native_bpf.summary}
          action={
            <Link to="/platform/ai/security/native-bpf" className="btn-primary text-sm">Open Native eBPF</Link>
          }
        />
      )}

      {fabricHealth && (fabricHealth.issues?.length ?? 0) > 0 && (
        <MacGlassPanel title="Fabric health" subtitle={fabricHealth.summary ?? fabricHealth.status}>
          <ul className="text-sm text-[var(--text-secondary)] space-y-1">
            {fabricHealth.issues?.slice(0, 5).map((issue) => (
              <li key={`${String(issue.host_id ?? '')}-${issue.summary}`} className={statusToneClass('warn')}>
                {issue.summary}
                {issue.host_id ? (
                  <>
                    {' '}
                    <Link to={`/platform/ai/machines/${issue.host_id}`} className={`text-xs ${hubLinkClasses()}`}>
                      {issue.host_id}
                    </Link>
                    {' · '}
                    <Link to="/platform/ai/security/enforcement" className={`text-xs ${hubLinkClasses()}`}>
                      enforcement
                    </Link>
                  </>
                ) : null}
              </li>
            ))}
          </ul>
        </MacGlassPanel>
      )}

      {threat && (
        <>
          <AppleDestinationList items={SECURITY_DESTINATIONS} />

          <MacGlassPanel
            title="eBPF sensor matrix"
            subtitle={
              unhealthySensors.length > 0
                ? `${unhealthySensors.length} online host(s) without a healthy machina-bpfd`
                : 'machina-bpfd status on every controller host'
            }
          >
            {sensorMatrix.length === 0 ? (
              <p className="text-sm text-[var(--text-muted)]">No hosts enrolled.</p>
            ) : (
              <ul className="text-sm space-y-2">
                {sensorMatrix.slice(0, 12).map((row) => (
                  <li key={row.host_id} className="flex flex-wrap items-center justify-between gap-2 border-b border-white/[0.04] pb-2">
                    <span className="text-[var(--text-secondary)]">
                      {row.hostname || row.host_id}
                      <span className={`ml-2 text-xs ${statusToneClass(row.sensor_status === 'healthy' ? 'ok' : 'warn')}`}>
                        {row.sensor_status}
                      </span>
                      <span className="text-[var(--text-muted)] text-xs ml-2">{row.host_state}</span>
                    </span>
                    <Link to={`/platform/ai/machines/${row.host_id}`} className={`text-xs ${hubLinkClasses()}`}>
                      Machine security
                    </Link>
                  </li>
                ))}
              </ul>
            )}
          </MacGlassPanel>

          {sensorRegistry.length > 0 && (
            <MacGlassPanel
              title="Sensor registry"
              subtitle="machina-bpfd instances reporting through their host agent"
            >
              <ul className="text-sm space-y-2">
                {sensorRegistry.slice(0, 10).map((row, i) => (
                  <li key={String(row.id ?? row.host_id ?? i)} className="flex flex-wrap items-center justify-between gap-2 border-b border-white/[0.04] pb-2">
                    <span className="text-[var(--text-secondary)]">
                      {String(row.hostname ?? row.name ?? row.host_id ?? 'sensor')}
                      {row.kind ? <span className="text-[var(--text-muted)] text-xs ml-2">{String(row.kind)}</span> : null}
                    </span>
                    <span className={`text-xs ${statusToneClass(row.healthy === false || row.status === 'unhealthy' ? 'warn' : 'ok')}`}>
                      {String(row.status ?? (row.healthy === false ? 'unhealthy' : 'healthy'))}
                    </span>
                  </li>
                ))}
              </ul>
            </MacGlassPanel>
          )}

          <MacGlassPanel title="Critical" subtitle="Requires attention">
            {critical.length === 0 ? (
              <p className="text-sm text-[var(--text-muted)]">No critical security events in the current window.</p>
            ) : (
              <ul className="space-y-2">
                {critical.slice(0, 8).map((ev, i) => (
                  <li key={ev.id ? String(ev.id) : `${String(ev.host_id ?? '')}-${String(ev.kind ?? ev.type ?? '')}-${i}`} className={`text-sm flex flex-wrap items-center justify-between gap-2 ${statusToneClass('error')}`}>
                    <span>{String(ev.description ?? ev.summary ?? ev.message ?? ev.anomaly_type ?? ev.kind ?? ev.type ?? 'event')}</span>
                    <EbpfActionMenu
                      hostId={ev.host_id ? String(ev.host_id) : undefined}
                      suggestedKind="deny_process"
                      suggestedMatch="/usr/bin/nc"
                      huntQueryId="shell-spawn"
                      compact
                    />
                  </li>
                ))}
              </ul>
            )}
          </MacGlassPanel>

          <MacGlassPanel title="Infrastructure security graph" subtitle={threat.security_graph_summary}>
            <SecurityGraphViz graph={graph} />
          </MacGlassPanel>

          <MacGlassPanel title="Security search" subtitle="Natural language event search">
            <div className="flex flex-wrap gap-2 mb-2">
              <input
                aria-label="Security search query"
                className="input text-sm flex-1 min-w-[14rem]"
                placeholder="Show every process that opened port 8080 last week"
                value={nlQuery}
                onChange={(e) => setNlQuery(e.target.value)}
                onKeyDown={(e) => e.key === 'Enter' && runNlSearch()}
              />
              <button type="button" className="btn-secondary text-sm" onClick={runNlSearch}>Search</button>
            </div>
            {nlResults && (
              <div className="space-y-2">
                <p className="text-sm text-[var(--text-muted)]">
                  {nlResults}
                  {nlLlm ? <span className="text-[var(--link)]/80 ml-1">· AI</span> : null}
                </p>
                <EbpfActionMenu suggestedKind="deny_process" suggestedMatch={nlQuery.trim() || '/usr/bin/nc'} huntQueryId="shell-spawn" compact />
              </div>
            )}
          </MacGlassPanel>

          <SecurityTimelinePanel events={timeline} />

          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              className="btn-secondary text-sm"
              onClick={() => void syncSecurityAlerts().then((r) => toast.success(r.summary)).catch((e: unknown) => toast.error(formatUserError(e)))}
            >
              Sync alerts to Notifications
            </button>
          </div>

        </>
      )}
    </PlatformPageChrome>
  )
}
