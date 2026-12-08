// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useState } from 'react'
import { getK8sDeployments, type K8sDeployment } from '../../../api/k8s'
import { appHealth } from '../../../utils/appHealth'

const REFRESH_MS = 30_000

export type Apps = ReturnType<typeof appHealth> & { stale: boolean; loaded: boolean }

/** The apps the local cluster runs; empty when there is no cluster. */
export function useApps(): Apps {
  const [rows, setRows] = useState<K8sDeployment[]>([])
  const [stale, setStale] = useState(false)
  const [loaded, setLoaded] = useState(false)
  useEffect(() => {
    let alive = true
    const load = () =>
      getK8sDeployments()
        .then((r) => { if (alive) { setRows(r.items); setStale(false) } })
        .catch(() => { if (alive) setStale(true) })
        .finally(() => { if (alive) setLoaded(true) })
    void load()
    const timer = window.setInterval(load, REFRESH_MS)
    return () => { alive = false; window.clearInterval(timer) }
  }, [])
  return { ...appHealth(rows), stale, loaded }
}
