// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useHostData } from './useHostData'
import CleanDashboard from './CleanDashboard'
import { hostRows } from './hostRows'
import { isRunning } from './VmRows'

/** Overview for a host without a fleet controller: its own capacity and machines. */
export default function HostDashboard({ onCreateVm }: { onCreateVm: () => void }) {
  const { vms, node, stats, error } = useHostData()
  const rows = hostRows(vms)
  const title = error ? 'This host is not answering.' : rows === null ? 'Connecting…' : rows.length === 0 ? 'Ready for your first machine.' : `${rows.filter(isRunning).length} of ${rows.length} running.`
  // libvirt reports cores per socket and threads per core, so the total is the product.
  const cpus = node ? (node.cpu_sockets || 1) * (node.cpu_cores || 1) * (node.cpu_threads || 1) : 0
  const gib = (mb: number) => Math.round(mb / 1024)

  return (
    <CleanDashboard
      testId="host-dashboard"
      eyebrow={node?.hostname ?? 'This host'}
      title={title}
      vms={rows}
      onCreateVm={onCreateVm}
      notices={error ? <p className="clean-dim">{error}</p> : null}
      capacity={[
        { label: 'CPU', percent: stats?.cpu_percent ?? null, detail: cpus ? `${cpus} CPUs` : '' },
        { label: 'Memory', percent: stats?.memory_percent ?? null, detail: stats ? `${gib(stats.memory_used_mb)} of ${gib(stats.memory_total_mb)} GB` : '' },
        { label: 'Storage', percent: stats?.disk_percent ?? null, detail: stats ? `${Math.round(stats.disk_used_gb)} of ${Math.round(stats.disk_total_gb)} GB` : '' },
      ]}
      footer={<p className="clean-dim clean-note" data-testid="platform-not-configured">Fleet features are off because this host has no machina-controller.</p>}
    />
  )
}
