// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import type { ReactNode } from 'react'
import { Link } from 'react-router'
import VmRows, { type VmRow } from './VmRows'

export type Capacity = { label: string; percent: number | null; detail: string }

function Stat({ label, percent, detail }: Capacity) {
  const value = percent === null ? null : Math.max(0, Math.min(100, Math.round(percent)))
  return (
    <div className="dash-stat">
      <span className="dash-stat-label">{label}</span>
      <b role="img" aria-label={value === null ? `${label}: no data` : `${label} ${value} percent`}>{value === null ? '—' : `${value}%`}</b>
      <span className="dash-bar" aria-hidden><i style={{ width: `${value ?? 0}%` }} data-high={value !== null && value >= 85} /></span>
      <small className="clean-dim">{detail}</small>
    </div>
  )
}

export type Notice = { to: string; text: string }

/** The first problem gets the card; the rest sit under it as quiet rows. */
function Attention({ items }: { items: Notice[] }) {
  if (items.length === 0) return null
  const [first, ...rest] = items
  return (
    <section className="vm-card" data-testid="attention-reasons" aria-label="Needs attention">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="min-w-0 flex-1 basis-80">
          <p className="dash-kicker">{items.length === 1 ? 'One thing to look at' : `${items.length} things to look at`}</p>
          <h2 className="mt-1">{first.text}</h2>
        </div>
        <Link to={first.to} className="btn-primary text-sm">Review</Link>
      </div>
      {rest.length > 0 ? (
        <ul className="mt-4">
          {rest.map((r) => (
            <li key={r.text}>
              <Link to={r.to} className="clean-row"><span className="min-w-0 flex-1">{r.text}</span><span className="clean-dim" aria-hidden>›</span></Link>
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  )
}

type Props = {
  eyebrow: string
  title: string
  capacity: Capacity[]
  /** null while the list is still loading. */
  vms: VmRow[] | null
  onCreateVm: () => void
  /** Problems worth a look. */
  attention?: Notice[]
  /** Why the page has no data, shown under the headline. */
  error?: ReactNode
  footer?: ReactNode
  testId?: string
  status?: string
  capacityTestId?: string
}

/** The dashboard: a headline, two actions, capacity and machines. */
export default function CleanDashboard({ eyebrow, title, capacity, vms, onCreateVm, attention = [], error, footer, testId, status, capacityTestId }: Props) {
  return (
    <div className="clean-page dash-page" data-testid={testId} data-status={status}>
      <header className="dash-hero">
        <p className="clean-dim">{eyebrow}</p>
        <h1 className="clean-title">{title}</h1>
        {error}
        <div className="clean-actions">
          <button type="button" className="btn-primary" onClick={onCreateVm}>New VM</button>
          <Link to="/platform/vms" className="btn-secondary">View machines</Link>
        </div>
      </header>

      <Attention items={attention} />

      <section className="dash-stats" data-testid={capacityTestId} aria-label="Capacity">
        {capacity.map((c) => <Stat key={c.label} {...c} />)}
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
