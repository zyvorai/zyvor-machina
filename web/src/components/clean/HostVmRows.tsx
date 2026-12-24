// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { Link } from 'react-router'
import { vmDetailRoute, vmScopeKey, type VmInfo } from '../../api/vm'

const gb = (mb: number) => (mb >= 1024 ? `${Math.round((mb / 1024) * 10) / 10} GB` : `${mb} MB`)
export const isRunning = (vm: VmInfo) => vm.state.toLowerCase() === 'running'

export default function HostVmRows({ vms, empty }: { vms: VmInfo[]; empty: string }) {
  if (vms.length === 0) return <p className="clean-row clean-dim">{empty}</p>
  return (
    <ul>
      {vms.map((vm) => (
        <li key={vmScopeKey(vm)}>
          <Link to={vmDetailRoute(vm.name, vm.libvirt_connection)} className="clean-row">
            <i className={`clean-dot${isRunning(vm) ? ' is-on' : ''}`} aria-hidden />
            <span className="clean-name">{vm.name}</span>
            <span className="clean-state">{vm.state}</span>
            <span className="clean-dim">{vm.guest_ip || '—'}</span>
            <span className="clean-dim">{vm.vcpus} vCPU · {gb(vm.memory_mb)}</span>
            <span className="clean-dim" aria-hidden>›</span>
          </Link>
        </li>
      ))}
    </ul>
  )
}
