// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import type { PlatformVm } from '../../api/platform'
import type { VmRow } from './VmRows'

export const fleetRows = (vms: PlatformVm[]): VmRow[] =>
  vms.map((vm) => ({ key: vm.id, to: `/platform/vms/${vm.id}`, name: vm.name, state: vm.observed_state, ip: vm.guest_ip, vcpus: vm.vcpus, memoryMb: vm.memory_mib }))
