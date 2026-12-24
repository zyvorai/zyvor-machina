// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { vmDetailRoute, vmScopeKey, type VmInfo } from '../../api/vm'
import type { VmRow } from './VmRows'

export const hostRows = (vms: VmInfo[] | null): VmRow[] | null =>
  vms && vms.map((vm) => ({ key: vmScopeKey(vm), to: vmDetailRoute(vm.name, vm.libvirt_connection), name: vm.name, state: vm.state, ip: vm.guest_ip, vcpus: vm.vcpus, memoryMb: vm.memory_mb }))
