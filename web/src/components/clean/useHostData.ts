// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useEffect, useState } from 'react'
import { getHostStats, type HostStats } from '../../api/extras'
import { getNodeInfo, type NodeInfo } from '../../api/node'
import { listVMs, type VmInfo } from '../../api/vm'
import { formatUserError } from '../../utils/apiError'

/** This host's machines and capacity, straight from the daemon (no controller needed). */
export function useHostData() {
  const [vms, setVms] = useState<VmInfo[] | null>(null)
  const [node, setNode] = useState<NodeInfo | null>(null)
  const [stats, setStats] = useState<HostStats | null>(null)
  const [error, setError] = useState<string | null>(null)

  const load = useCallback(async () => {
    const [v, n, s] = await Promise.allSettled([listVMs(), getNodeInfo(), getHostStats()])
    if (v.status === 'fulfilled') { setVms(v.value); setError(null) } else setError(formatUserError(v.reason))
    if (n.status === 'fulfilled') setNode(n.value)
    if (s.status === 'fulfilled') setStats(s.value)
  }, [])

  useEffect(() => {
    void load()
    const id = window.setInterval(() => void load(), 15_000)
    return () => window.clearInterval(id)
  }, [load])

  return { vms, node, stats, error, load }
}
