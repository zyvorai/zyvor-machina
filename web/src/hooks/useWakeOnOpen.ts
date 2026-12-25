// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useRef } from 'react'
import { getSleepPolicy, wakeVm } from '../api/nativeVms'
import { useToastContext } from '../contexts/ToastContext'
import { formatUserError } from '../utils/apiError'

/** Opening a sleeping VM's console wakes it. */
export function useWakeOnOpen(vmId: string | undefined) {
  const toast = useToastContext()
  const woken = useRef<string | null>(null)
  useEffect(() => {
    if (!vmId || woken.current === vmId) return
    woken.current = vmId
    void getSleepPolicy(vmId)
      .then(async (p) => {
        if (p?.desired_state !== 'sleeping') return
        toast.info('This VM was asleep — waking it.')
        await wakeVm(vmId).catch((e: unknown) => toast.error(`Wake failed: ${formatUserError(e)}`))
      })
      // No controller, or not a controller VM: nothing to wake.
      .catch(() => {})
  }, [vmId, toast])
}
