// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useState } from 'react'
import { Link } from 'react-router'
import { getK8sDeployments, type K8sDeployment } from '../../../api/k8s'
import type { PlatformHost, PlatformVm } from '../../../api/platform'
import RingGauge from '../../../components/kit/RingGauge'
import { ZYRA_ASSISTANT_NAME } from '../../../config/aiBrand'
import { appHealth } from '../../../utils/appHealth'
import { dispatchOpenSpotlight } from '../../../utils/platformJarvisShell'
import type { MissionControlFleetState } from './useMissionControlFleet'

const REFRESH_MS = 30_000
const MAX_HOSTS = 9
const MAX_CHIPS = 12

type Apps = ReturnType<typeof appHealth> & { stale: boolean }

/** The apps the local cluster runs; empty when there is no cluster. */
function useApps(): Apps {
  const [rows, setRows] = useState<K8sDeployment[]>([])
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
  return { ...appHealth(rows), stale }
}

function percent(used: number | undefined, total: number | undefined): number | null {
  return total && total > 0 ? ((used ?? 0) / total) * 100 : null
}

function AppChips({ apps, system, stale }: Apps) {
  return (
    <div className="nl-machine-row">
      <span className="nl-machine-label">Apps</span>
      <ul className="nl-chip-row nl-machine-chips" aria-label="App status">
        {apps.map((a) => (
          <li key={a.key} className="nl-chip" data-tone={!stale && a.state === 'up' ? 'ok' : 'warn'}>
            <Link to="/k8s/workloads" className="nl-chip-link" title={`${a.ready} of ${a.desired} ready`}>
              <i aria-hidden />{a.key} {stale ? '?' : `${a.ready}/${a.desired}`}
            </Link>
          </li>
        ))}
        {system.total > 0 && (
          <li className="nl-chip" data-tone={!stale && system.up === system.total ? 'ok' : 'warn'}>
            <Link to="/k8s/workloads" className="nl-chip-link"><i aria-hidden />cluster services {stale ? '?' : `${system.up}/${system.total}`}</Link>
          </li>
        )}
      </ul>
    </div>
  )
}

function VmChips({ vms }: { vms: PlatformVm[] }) {
  // Anything not running first, so a problem is never hidden behind "+N more".
  const sorted = [...vms].sort(
    (a, b) => Number(a.observed_state === 'running') - Number(b.observed_state === 'running') || a.name.localeCompare(b.name),
  )
  return (
    <div className="nl-machine-row">
      <span className="nl-machine-label">VMs</span>
      {sorted.length === 0 ? (
        <span className="text-sm text-[var(--text-muted)]">None yet</span>
      ) : (
        <ul className="nl-chip-row nl-machine-chips" aria-label="Virtual machines">
          {sorted.slice(0, MAX_CHIPS).map((v) => (
            <li key={v.id} className="nl-chip" data-tone={v.observed_state === 'running' ? 'ok' : 'off'}>
              <Link to={`/platform/vms/${v.id}`} className="nl-chip-link" title={v.observed_state}>
                <i aria-hidden />{v.name}
                <span className="sr-only"> ({v.observed_state})</span>
              </Link>
            </li>
          ))}
          {sorted.length > MAX_CHIPS && (
            <li className="nl-chip"><Link to="/platform/vms" className="nl-chip-link">+{sorted.length - MAX_CHIPS} more</Link></li>
          )}
        </ul>
      )}
    </div>
  )
}

function HostCard({ host, vms, storage, apps }: { host: PlatformHost; vms: PlatformVm[]; storage: number | null; apps: Apps | null }) {
  const online = host.state !== 'offline'
  const status = !online ? 'Offline' : host.maintenance_mode ? 'Maintenance' : 'Online'
  return (
    <article className="nl-machine" aria-label={`${host.hostname}, ${status}`} data-online={online}>
      <header className="nl-machine-head">
        <Link to={`/platform/hosts/${host.id}`} className="nl-machine-name">{host.hostname}</Link>
        <span className="nl-machine-status" data-tone={status === 'Online' ? 'ok' : 'warn'}><i aria-hidden />{status}</span>
      </header>
      <div className="nl-machine-gauges">
        <RingGauge size={84} label="CPU" value={online && Number.isFinite(host.cpu_percent) ? host.cpu_percent : null} />
        <RingGauge
          size={84}
          label="Memory"
          value={online ? percent(host.memory_used_mib, host.memory_total_mib) : null}
          sub={host.memory_total_mib > 0 ? `${Math.round(host.memory_total_mib / 1024)} GiB` : undefined}
        />
        {storage != null && <RingGauge size={84} label="Storage" value={online ? storage : null} />}
      </div>
      {apps && <AppChips {...apps} />}
      <VmChips vms={vms} />
    </article>
  )
}

type Props = {
  state: MissionControlFleetState
  missingImagesCount?: number
}

/** The fleet as one picture: each machine, how full it is, and what is running on it by name. */
export default function MissionControlMachines({ state, missingImagesCount = 0 }: Props) {
  const { hosts, vms, capacity, loading, unprotected, needsAttention, updatedAt } = state
  const apps = useApps()
  const hasApps = apps.apps.length > 0 || apps.system.total > 0
  const standalone = state.notConfigured
  const down = Boolean(state.error) && !loading
  const live = !loading && !down && !standalone

  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 5000)
    return () => window.clearInterval(id)
  }, [])
  const ago = updatedAt ? Math.max(0, Math.round((now - updatedAt) / 1000)) : null

  const shown = [...hosts]
    .sort((a, b) => Number(a.state !== 'offline') - Number(b.state !== 'offline') || a.hostname.localeCompare(b.hostname))
    .slice(0, MAX_HOSTS)
  // The cluster cannot be pinned to one machine once there are several.
  const single = hosts.length === 1
  const storage = single ? percent(capacity?.storage_used_gib, capacity?.storage_capacity_gib) : null
  const unplaced = vms.filter((v) => !hosts.some((h) => h.id === v.host_id)).length
  const room = capacity?.estimated_small_vms_addable

  return (
    <section className="apple-section apple-section--tight" aria-label="Machines" data-testid="mission-control-briefing">
      <div className="nl-machines-head">
        <h2 className="apple-display apple-display--sm">
          {loading ? 'Scanning fleet…' : standalone ? 'No fleet controller' : down ? 'Control plane unreachable' : 'Fleet at a glance'}
        </h2>
        {live && (
          <span className="nl-live-pill">
            <i aria-hidden />{ago == null ? 'Connecting…' : `Live · updated ${ago < 5 ? 'just now' : `${ago}s ago`}`}
          </span>
        )}
      </div>

      {standalone && <p className="apple-lede">Fleet inventory needs machina-controller; this host runs daemon-only.</p>}
      {down && (
        <>
          <p className="apple-lede">Host and guest lists come from the platform controller. Fix the control plane, then retry.</p>
          <div className="apple-cta-row">
            <button type="button" className="btn-primary" onClick={() => void state.load()}>Retry inventory</button>
          </div>
        </>
      )}
      {live && hosts.length === 0 && (
        <>
          <p className="apple-lede">No hosts yet. Enroll a hypervisor, then manage guests from Machine Finder.</p>
          <div className="apple-cta-row"><Link to="/platform/enroll" className="btn-primary">Add host</Link></div>
        </>
      )}

      {!down && (
        <div className="nl-machines" data-single={single || hosts.length === 0}>
          {live && shown.map((h) => (
            <HostCard
              key={h.id}
              host={h}
              vms={vms.filter((v) => v.host_id === h.id)}
              storage={storage}
              apps={single && hasApps ? apps : null}
            />
          ))}
          {!single && hasApps && (
            <article className="nl-machine" aria-label="Apps">
              <header className="nl-machine-head"><span className="nl-machine-name">Cluster apps</span></header>
              <AppChips {...apps} />
            </article>
          )}
        </div>
      )}

      {live && (
        <>
          {(hosts.length > MAX_HOSTS || unplaced > 0 || room != null) && (
            <p className="nl-machines-note">
              {[
                hosts.length > MAX_HOSTS ? `${hosts.length - MAX_HOSTS} more hosts not shown.` : null,
                unplaced > 0 ? `${unplaced} VM${unplaced === 1 ? ' is' : 's are'} not placed on a host.` : null,
                room != null ? `Room for about ${room} more small VMs.` : null,
              ].filter(Boolean).join(' ')}
            </p>
          )}
          {(missingImagesCount > 0 || unprotected > 0 || needsAttention > 0) && (
          <nav className="apple-cta-row" aria-label="Briefing actions">
            {missingImagesCount > 0 && <Link to="/platform/vm-builder" className="apple-text-link">Missing golden images <span aria-hidden>›</span></Link>}
            {unprotected > 0 && <Link to="/platform/vms?folder=unprotected" className="apple-text-link">{unprotected} need backup <span aria-hidden>›</span></Link>}
            {needsAttention > 0 && (
              <button type="button" className="apple-text-link" onClick={() => dispatchOpenSpotlight('analyze fleet health and guest agents')}>
                Ask {ZYRA_ASSISTANT_NAME} <span aria-hidden>›</span>
              </button>
            )}
          </nav>
          )}
        </>
      )}
    </section>
  )
}
