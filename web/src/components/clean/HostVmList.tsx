// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useState } from 'react'
import { useHostData } from './useHostData'
import HostVmRows, { isRunning } from './HostVmRows'

const FILTERS = ['All', 'Running', 'Stopped'] as const

/** Virtual machines on a host without a fleet controller. */
export default function HostVmList({ onCreateVm }: { onCreateVm: () => void }) {
  const { vms, error, load } = useHostData()
  const [filter, setFilter] = useState<(typeof FILTERS)[number]>('All')
  const [query, setQuery] = useState('')
  const all = vms ?? []
  const running = all.filter(isRunning).length
  const shown = all.filter((vm) => (filter === 'All' || isRunning(vm) === (filter === 'Running')) && vm.name.toLowerCase().includes(query.trim().toLowerCase()))

  return (
    <div className="clean-page" data-testid="host-vm-list">
      <div className="clean-head">
        <div>
          <h1 className="clean-title">Virtual Machines</h1>
          <p className="clean-dim">{vms === null ? 'Loading…' : `${running} running · ${all.length - running} not running`}</p>
        </div>
        <button type="button" className="btn-primary" onClick={onCreateVm}>New VM</button>
      </div>
      {error ? (
        <p className="clean-dim">{error} <button type="button" className="clean-more" onClick={() => void load()}>Retry</button></p>
      ) : null}
      <div className="clean-toolbar">
        {FILTERS.map((f) => (
          <button key={f} type="button" className="clean-tab" aria-pressed={filter === f} onClick={() => setFilter(f)}>{f}</button>
        ))}
        <input className="clean-search" type="search" aria-label="Search machines" placeholder="Search" value={query} onChange={(e) => setQuery(e.target.value)} />
      </div>
      <section className="clean-card">
        <HostVmRows vms={shown} empty={vms === null ? 'Loading…' : all.length === 0 ? 'No virtual machines yet.' : 'No machines match.'} />
      </section>
    </div>
  )
}
