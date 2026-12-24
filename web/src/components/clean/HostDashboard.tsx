// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { Link } from 'react-router'
import { useHostData } from './useHostData'
import HostVmRows, { isRunning } from './HostVmRows'

function Ring({ label, percent, detail }: { label: string; percent: number | null; detail: string }) {
  const length = 264
  const value = percent === null ? 0 : Math.max(0, Math.min(100, Math.round(percent)))
  return (
    <div className="clean-ring">
      <svg viewBox="0 0 100 100" role="img" aria-label={percent === null ? `${label}: no data` : `${label} ${value} percent`}>
        <circle cx="50" cy="50" r="42" className="clean-ring-track" />
        {percent === null ? null : <circle cx="50" cy="50" r="42" className="clean-ring-value" strokeDasharray={`${(length * value) / 100} ${length}`} transform="rotate(-90 50 50)" />}
        <text x="50" y="56" textAnchor="middle">{percent === null ? '—' : `${value}%`}</text>
      </svg>
      <span>{label}</span>
      <small className="clean-dim">{detail}</small>
    </div>
  )
}

/** Overview for a host without a fleet controller: its own capacity and machines. */
export default function HostDashboard({ onCreateVm }: { onCreateVm: () => void }) {
  const { vms, node, stats, error } = useHostData()
  const running = vms?.filter(isRunning).length ?? 0
  const title = error ? 'This host is not answering.' : vms === null ? 'Connecting…' : vms.length === 0 ? 'Ready for your first machine.' : `${running} of ${vms.length} running.`
  // libvirt reports cores per socket and threads per core, so the total is the product.
  const cpus = node ? (node.cpu_sockets || 1) * (node.cpu_cores || 1) * (node.cpu_threads || 1) : 0
  const gib = (mb: number) => Math.round(mb / 1024)

  return (
    <div className="clean-page" data-testid="host-dashboard">
      <p className="clean-dim">{node?.hostname ?? 'This host'}</p>
      <h1 className="clean-title">{title}</h1>
      {error ? <p className="clean-dim">{error}</p> : null}
      <div className="clean-actions">
        <button type="button" className="btn-primary" onClick={onCreateVm}>New VM</button>
        <Link to="/platform/vms" className="btn-secondary">View machines</Link>
      </div>

      <section className="clean-card">
        <h2>Capacity</h2>
        <div className="clean-rings">
          <Ring label="CPU" percent={stats?.cpu_percent ?? null} detail={cpus ? `${cpus} CPUs` : ''} />
          <Ring label="Memory" percent={stats?.memory_percent ?? null} detail={stats ? `${gib(stats.memory_used_mb)} of ${gib(stats.memory_total_mb)} GB` : ''} />
          <Ring label="Storage" percent={stats?.disk_percent ?? null} detail={stats ? `${Math.round(stats.disk_used_gb)} of ${Math.round(stats.disk_total_gb)} GB` : ''} />
        </div>
      </section>

      <section className="clean-card">
        <h2>Virtual machines</h2>
        <HostVmRows vms={(vms ?? []).slice(0, 6)} empty={vms === null ? 'Loading…' : 'No virtual machines yet.'} />
        {(vms?.length ?? 0) > 6 ? <Link to="/platform/vms" className="clean-more">All {vms!.length} machines ›</Link> : null}
      </section>

      <p className="clean-dim clean-note" data-testid="platform-not-configured">
        Fleet features are off because this host has no machina-controller.
      </p>
    </div>
  )
}
