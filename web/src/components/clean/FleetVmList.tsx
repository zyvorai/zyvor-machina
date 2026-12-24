// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useEffect, useState } from 'react'
import { Link } from 'react-router'
import { listPlatformVms, type PlatformVm } from '../../api/platform'
import { formatUserError } from '../../utils/apiError'
import CleanVmList from './CleanVmList'
import { fleetRows } from './fleetRows'

/** The fleet's machines. Folders, lenses and bulk actions live in the advanced view. */
export default function FleetVmList({ onCreateVm }: { onCreateVm: () => void }) {
  const [vms, setVms] = useState<PlatformVm[] | null>(null)
  const [error, setError] = useState<string | null>(null)

  const load = useCallback(async () => {
    try {
      const v = await listPlatformVms()
      setVms(Array.isArray(v) ? v : [])
      setError(null)
    } catch (e: unknown) {
      setError(formatUserError(e))
    }
  }, [])

  useEffect(() => {
    void load()
    const id = window.setInterval(() => void load(), 15_000)
    return () => window.clearInterval(id)
  }, [load])

  return (
    <div data-testid="machine-finder-page">
      <CleanVmList testId="fleet-vm-list" vms={vms && fleetRows(vms)} error={error} onRetry={() => void load()} onCreateVm={onCreateVm} extra={<Link to="/platform/vms?lens=table" className="clean-more">Advanced view</Link>} />
    </div>
  )
}
