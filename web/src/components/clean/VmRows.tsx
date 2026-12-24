// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { Link } from 'react-router'

export type VmRow = { key: string; to: string; name: string; state: string; ip?: string | null; vcpus: number; memoryMb: number }

const gb = (mb: number) => (mb >= 1024 ? `${Math.round((mb / 1024) * 10) / 10} GB` : `${mb} MB`)
export const isRunning = (vm: { state: string }) => vm.state.toLowerCase() === 'running'

export default function VmRows({ rows, empty }: { rows: VmRow[]; empty: string }) {
  if (rows.length === 0) return <p className="clean-row clean-dim">{empty}</p>
  return (
    <ul>
      {rows.map((vm) => (
        <li key={vm.key}>
          <Link to={vm.to} className="clean-row">
            <i className={`clean-dot${isRunning(vm) ? ' is-on' : ''}`} aria-hidden />
            <span className="clean-name">{vm.name}</span>
            <span className="clean-state">{vm.state}</span>
            <span className="clean-dim">{vm.ip || '—'}</span>
            <span className="clean-dim">{vm.vcpus && vm.memoryMb ? `${vm.vcpus} vCPU · ${gb(vm.memoryMb)}` : '—'}</span>
            <span className="clean-dim" aria-hidden>›</span>
          </Link>
        </li>
      ))}
    </ul>
  )
}
