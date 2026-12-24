// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { Link } from 'react-router'
import { formatFleetDisplayTitle } from '../../utils/fleetDisplayName'
import { appProblems } from '../../utils/appHealth'
import { countAlertNotices } from '../../utils/fleetAlerts'
import type { Apps } from '../../pages/platform/MissionControl/useApps'
import type { MissionControlFleetState } from '../../pages/platform/MissionControl/useMissionControlFleet'
import CleanDashboard from './CleanDashboard'
import { fleetRows } from './fleetRows'
import { isRunning } from './VmRows'

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`

type Props = { state: MissionControlFleetState; apps: Apps; missingImages: number; onCreateVm: () => void }

export default function FleetDashboard({ state, apps, missingImages, onCreateVm }: Props) {
  const { hosts, vms, cluster, capacity, loading, onlineHosts, unprotected, needsAttention } = state
  const down = Boolean(state.error) && !loading
  const rows = loading || down ? null : fleetRows(vms)
  const offline = hosts.length - onlineHosts
  const alerts = countAlertNotices(state.notices)

  const notices = down || loading ? [] : [
    ...appProblems(apps).map((text) => ({ to: '/k8s/workloads', text })),
    ...(hosts.length === 0 ? [{ to: '/platform/enroll', text: 'No hosts yet' }] : []),
    ...(offline > 0 ? [{ to: '/platform/hosts', text: `${plural(offline, 'host')} offline` }] : []),
    ...(state.failedTasks > 0 ? [{ to: '/platform/tasks', text: plural(state.failedTasks, 'failed task') }] : []),
    ...(alerts > 0 ? [{ to: '/platform/notifications', text: plural(alerts, 'unread alert') }] : []),
    ...(needsAttention > 0 ? [{ to: '/platform/vms?folder=needs_attention', text: `${needsAttention} ${needsAttention === 1 ? 'machine needs' : 'machines need'} attention` }] : []),
    ...(unprotected > 0 ? [{ to: '/platform/vms?folder=unprotected', text: `${unprotected} without backup` }] : []),
    ...(missingImages > 0 ? [{ to: '/platform/vm-builder', text: 'Missing golden images' }] : []),
  ]
  const status = loading ? 'connecting' : down ? 'offline' : notices.length > 0 ? 'degraded' : 'operational'
  const title = loading ? 'Connecting…' : down ? 'Control plane offline.' : rows!.length === 0 ? 'Ready for your first machine.' : `${rows!.filter(isRunning).length} of ${rows!.length} running.`

  const online = hosts.filter((h) => h.state !== 'offline')
  const memTotal = online.reduce((n, h) => n + h.memory_total_mib, 0)
  const memUsed = online.reduce((n, h) => n + h.memory_used_mib, 0)
  const cpu = online.length ? online.reduce((n, h) => n + (h.cpu_percent || 0), 0) / online.length : null
  const diskTotal = capacity?.storage_capacity_gib ?? 0
  const diskUsed = capacity?.storage_used_gib ?? 0

  return (
    <CleanDashboard
      testId="mission-control-hero"
      status={status}
      capacityTestId="mission-control-briefing"
      eyebrow={formatFleetDisplayTitle(cluster, hosts)}
      title={title}
      vms={rows}
      onCreateVm={onCreateVm}
      notices={down ? (
        <p className="clean-dim">{state.error} <button type="button" className="clean-more" onClick={() => void state.load()}>Retry</button></p>
      ) : notices.length > 0 ? (
        <p className="clean-notices" data-testid="attention-reasons">
          {notices.map((r) => <Link key={r.text} to={r.to} className="clean-more">{r.text} ›</Link>)}
        </p>
      ) : null}
      capacity={[
        { label: 'CPU', percent: down ? null : cpu, detail: plural(online.length, 'host') },
        { label: 'Memory', percent: !down && memTotal > 0 ? (memUsed / memTotal) * 100 : null, detail: memTotal > 0 ? `${Math.round(memUsed / 1024)} of ${Math.round(memTotal / 1024)} GB` : '' },
        { label: 'Storage', percent: !down && diskTotal > 0 ? (diskUsed / diskTotal) * 100 : null, detail: diskTotal > 0 ? `${Math.round(diskUsed)} of ${Math.round(diskTotal)} GB` : '' },
      ]}
      footer={hosts.length > 0 && !down ? <Link to="/platform/hosts" className="clean-more">{onlineHosts} of {plural(hosts.length, 'host')} online ›</Link> : null}
    />
  )
}
