// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { appProblems } from '../../../utils/appHealth'
import { countAlertNotices } from '../../../utils/fleetAlerts'
import { AlertTriangle } from 'lucide-react'
import { Link } from 'react-router'
import { formatFleetDisplayTitle } from '../../../utils/fleetDisplayName'
import type { Apps } from './useApps'
import type { MissionControlFleetState } from './useMissionControlFleet'

type Props = {
  state: MissionControlFleetState
  apps: Apps
  warnings: number
  onCreateVm: () => void
}

export default function MissionControlHero({ state, apps, warnings, onCreateVm }: Props) {
  const { cluster, hosts, onlineHosts, needsAttention, attentionMode, setAttentionMode } = state
  const fleetTitle = formatFleetDisplayTitle(cluster, hosts)
  const appTrouble = appProblems(apps)
  const healthy = !state.loading && hosts.length > 0 && warnings === 0 && onlineHosts === hosts.length && appTrouble.length === 0

  const controlPlaneDown = Boolean(state.error)
  const standalone = state.notConfigured
  // Never claim all is well before the apps have answered.
  const status: 'connecting' | 'offline' | 'degraded' | 'operational' = state.loading || (healthy && !apps.loaded)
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
    ...appTrouble.map((text) => ({ to: '/k8s/workloads', text })),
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
              <Link key={r.text} to={r.to} className="apple-text-link">
                {r.text} <span aria-hidden>›</span>
              </Link>
            ))}
          </p>
        )}
        <div className="apple-cta-row">
          <button type="button" onClick={onCreateVm} className="btn-primary">
            New VM
          </button>
          {needsAttention > 0 && (
            <button
              type="button"
              className={`apple-text-link ${attentionMode ? 'text-[var(--machina-status-warn)]' : ''}`}
              onClick={() => setAttentionMode(!attentionMode)}
              data-testid="attention-mode-toggle"
            >
              <AlertTriangle className="w-4 h-4" />
              {needsAttention} {needsAttention === 1 ? 'needs' : 'need'} attention
            </button>
          )}
        </div>
      </header>
    </>
  )
}
