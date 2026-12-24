// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import type { ReactNode } from 'react'
import { Link } from 'react-router'
import VmRows, { type VmRow } from './VmRows'

export type Capacity = { label: string; percent: number | null; detail: string }

function Ring({ label, percent, detail }: Capacity) {
  const length = 264
  const value = percent === null ? 0 : Math.max(0, Math.min(100, Math.round(percent)))
  return (
    <div className="clean-ring">
      <svg viewBox="0 0 100 100" role="img" aria-label={percent === null ? `${label}: no data` : `${label} ${value} percent`}>
        <circle cx="50" cy="50" r="42" className="clean-ring-track" />
        {value === 0 ? null : <circle cx="50" cy="50" r="42" className="clean-ring-value" strokeDasharray={`${(length * value) / 100} ${length}`} transform="rotate(-90 50 50)" />}
        <text x="50" y="56" textAnchor="middle">{percent === null ? '—' : `${value}%`}</text>
      </svg>
      <span>{label}</span>
      <small className="clean-dim">{detail}</small>
    </div>
  )
}

type Props = {
  eyebrow: string
  title: string
  capacity: Capacity[]
  /** null while the list is still loading. */
  vms: VmRow[] | null
  onCreateVm: () => void
  /** Problems worth a look, shown under the headline. */
  notices?: ReactNode
  footer?: ReactNode
  testId?: string
  status?: string
  capacityTestId?: string
}

/** The dashboard: a headline, two actions, capacity and machines. */
export default function CleanDashboard({ eyebrow, title, capacity, vms, onCreateVm, notices, footer, testId, status, capacityTestId }: Props) {
  return (
    <div className="clean-page" data-testid={testId} data-status={status}>
      <p className="clean-dim">{eyebrow}</p>
      <h1 className="clean-title">{title}</h1>
      {notices}
      <div className="clean-actions">
        <button type="button" className="btn-primary" onClick={onCreateVm}>New VM</button>
        <Link to="/platform/vms" className="btn-secondary">View machines</Link>
      </div>

      <section className="clean-card" data-testid={capacityTestId}>
        <h2>Capacity</h2>
        <div className="clean-rings">{capacity.map((c) => <Ring key={c.label} {...c} />)}</div>
      </section>

      <section className="clean-card">
        <h2>Virtual machines</h2>
        <VmRows rows={(vms ?? []).slice(0, 6)} empty={vms === null ? 'Loading…' : 'No virtual machines yet.'} />
        {(vms?.length ?? 0) > 6 ? <Link to="/platform/vms" className="clean-more">All {vms!.length} machines ›</Link> : null}
      </section>
      {footer}
    </div>
  )
}
