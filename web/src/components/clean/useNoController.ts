// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useState } from 'react'
import { getClusterSummary, isPlatformNotConfigured } from '../../api/platform'

/** True once the daemon has said there is no controller behind it. */
export function useNoController(): boolean {
  const [missing, setMissing] = useState(false)
  useEffect(() => {
    let alive = true
    getClusterSummary().catch((e: unknown) => { if (alive && isPlatformNotConfigured(e)) setMissing(true) })
    return () => { alive = false }
  }, [])
  return missing
}
