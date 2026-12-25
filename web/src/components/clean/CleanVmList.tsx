// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useState, type ReactNode } from 'react'
import VmRows, { isRunning, type VmRow } from './VmRows'

const FILTERS = ['All', 'Running', 'Stopped'] as const

type Props = {
  vms: VmRow[] | null
  error?: string | null
  onRetry: () => void
  onCreateVm: () => void
  /** Extra control at the end of the filter bar. */
  extra?: ReactNode
  testId: string
}

export default function CleanVmList({ vms, error, onRetry, onCreateVm, extra, testId }: Props) {
  const [filter, setFilter] = useState<(typeof FILTERS)[number]>('All')
  const [query, setQuery] = useState('')
  const all = vms ?? []
  const running = all.filter(isRunning).length
  const counts = { All: all.length, Running: running, Stopped: all.length - running }
  const shown = all.filter((vm) => (filter === 'All' || isRunning(vm) === (filter === 'Running')) && vm.name.toLowerCase().includes(query.trim().toLowerCase()))

  return (
    <div className="clean-page dash-page" data-testid={testId}>
      <header className="dash-hero">
        <h1 className="clean-title">Virtual Machines</h1>
        <p className="clean-dim">{vms === null ? (error ? 'Unavailable' : 'Loading…') : `${running} running · ${all.length - running} not running`}</p>
        {error ? (
          <p className="clean-dim">{error} <button type="button" className="clean-more" onClick={onRetry}>Retry</button></p>
        ) : null}
        <div className="clean-actions">
          <button type="button" className="btn-primary" onClick={onCreateVm}>New VM</button>
        </div>
      </header>

      {/* The large numbers are the filters. */}
      <div className="dash-stats" role="group" aria-label="Filter machines">
        {FILTERS.map((f) => (
          <button key={f} type="button" className="dash-stat dash-filter" aria-pressed={filter === f} onClick={() => setFilter(f)}>
            <span className="dash-stat-label">{f}</span>
            <b>{vms === null ? '—' : counts[f]}</b>
          </button>
        ))}
      </div>

      <section className="clean-card">
        <div className="clean-toolbar">
          <input className="clean-search" type="search" aria-label="Search machines" placeholder="Search machines" value={query} onChange={(e) => setQuery(e.target.value)} />
          {extra}
        </div>
        <VmRows rows={shown} empty={vms === null ? (error ? 'Nothing to show.' : 'Loading…') : all.length === 0 ? 'No virtual machines yet.' : 'No machines match.'} />
      </section>
    </div>
  )
}
