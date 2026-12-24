// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useHostData } from './useHostData'
import CleanVmList from './CleanVmList'
import { hostRows } from './hostRows'

/** Virtual machines on a host without a fleet controller. */
export default function HostVmList({ onCreateVm }: { onCreateVm: () => void }) {
  const { vms, error, load } = useHostData()
  return <CleanVmList testId="host-vm-list" vms={hostRows(vms)} error={error} onRetry={() => void load()} onCreateVm={onCreateVm} />
}
