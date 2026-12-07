// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { countAlertNotices } from '../../../utils/fleetAlerts'
import { AlertTriangle, Search } from 'lucide-react'
import { Link } from 'react-router'
import { formatFleetDisplayTitle } from '../../../utils/fleetDisplayName'
import { dispatchOpenSpotlight } from '../../../utils/platformJarvisShell'
import MissionControlHeroArt from './MissionControlHeroArt'
import type { MissionControlFleetState } from './useMissionControlFleet'

type Props = {
  state: MissionControlFleetState
  warnings: number
  onCreateVm: () => void
}

export default function MissionControlHero({ state, warnings, onCreateVm }: Props) {
  const { cluster, hosts, running, onlineHosts, storagePct, needsAttention, attentionMode, setAttentionMode } = state
  const fleetTitle = formatFleetDisplayTitle(cluster, hosts)
  const healthy = !state.loading && hosts.length > 0 && warnings === 0 && onlineHosts === hosts.length

  const controlPlaneDown = Boolean(state.error)
  const standalone = state.notConfigured
  const status: 'connecting' | 'offline' | 'degraded' | 'operational' = state.loading
    ? 'connecting'
    : controlPlaneDown
      ? 'offline'
      : healthy
        ? 'operational'
        : 'degraded'
  const word = standalone ? 'Single-host mode' : {
    connecting: 'Connecting…',
    offline: 'Control plane offline',
    degraded: 'Needs attention.',
    operational: needsAttention > 0 ? 'Up and running.' : 'All systems go.',
  }[status]

  const offline = hosts.length - onlineHosts
  const noticeCount = countAlertNotices(state.notices)
  const reasons = status !== 'degraded' || standalone ? [] : [
    ...(hosts.length === 0 ? [{ to: '/platform/enroll', text: 'No hosts yet' }] : []),
    ...(offline > 0 ? [{ to: '/platform/hosts', text: `${offline} host${offline === 1 ? '' : 's'} offline` }] : []),
    ...(state.failedTasks > 0 ? [{ to: '/platform/tasks', text: `${state.failedTasks} failed task${state.failedTasks === 1 ? '' : 's'}` }] : []),
    ...(noticeCount > 0 ? [{ to: '/platform/notifications', text: `${noticeCount} unread alert${noticeCount === 1 ? '' : 's'}` }] : []),
  ]

  const hour = new Date().getHours()
  const hello = hour < 12 ? 'Good morning' : hour < 18 ? 'Good afternoon' : 'Good evening'

  return (
    <>
      <header className="apple-section apple-hero-band mc-hero" data-testid="mission-control-hero" data-status={status}>
        <p className="mc-hero-eyebrow">Machina · {fleetTitle}</p>
        <h1 className="mc-hero-title">{word}</h1>
        <p className="apple-lede">
          {standalone
            ? 'No platform controller is configured on this host, so fleet inventory is not shown. VM management on this host works as usual.'
            : controlPlaneDown
            ? 'Machina controller is unreachable — inventory and fleet metrics are unavailable until it recovers.'
            : `${hello}. Your private cloud, on one calm screen.`}
        </p>
        {reasons.length > 0 && (
          <p className="apple-cta-row" data-testid="attention-reasons">
            {reasons.map((r) => (
              <Link key={r.to} to={r.to} className="apple-text-link">
                {r.text} <span aria-hidden>›</span>
              </Link>
            ))}
          </p>
        )}
        <div className="apple-cta-row">
          <button type="button" onClick={onCreateVm} className="btn-primary">
            New VM
          </button>
          <Link to="/platform/vms" className="apple-text-link">
            Machine Finder <span aria-hidden>›</span>
          </Link>
          <button type="button" className="apple-text-link" onClick={() => dispatchOpenSpotlight()}>
            <Search className="w-4 h-4" />
            Search
            <span className="font-mono text-[12px] text-[var(--text-muted)] ml-1">⌘K</span>
          </button>
          {needsAttention > 0 && (
            <button
              type="button"
              className={`apple-text-link ${attentionMode ? 'text-[var(--machina-status-warn)]' : ''}`}
              onClick={() => setAttentionMode(!attentionMode)}
              data-testid="attention-mode-toggle"
            >
              <AlertTriangle className="w-4 h-4" />
              {needsAttention} need attention
            </button>
          )}
        </div>
        {!state.loading && !controlPlaneDown && !standalone ? (
          <MissionControlHeroArt hosts={hosts.length} online={onlineHosts} running={running} />
        ) : null}
        {!state.loading && !controlPlaneDown && !standalone ? (
          <ul className="nl-chip-row" aria-label="Fleet status">
            <li className="nl-chip" data-tone={onlineHosts === hosts.length && hosts.length > 0 ? 'ok' : 'warn'}><i aria-hidden />{onlineHosts}/{hosts.length} hosts online</li>
            <li className="nl-chip" data-tone="info"><i aria-hidden />{running} VM{running === 1 ? '' : 's'} running</li>
            <li className="nl-chip" data-tone={warnings > 0 ? 'warn' : 'ok'}><i aria-hidden />{warnings > 0 ? `${warnings} alert${warnings === 1 ? '' : 's'}` : 'No alerts'}</li>
          </ul>
        ) : null}
      </header>

    </>
  )
}
