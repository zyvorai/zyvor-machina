// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useRef } from 'react'
import { getSleepPolicy, wakeVm } from '../api/nativeVms'
import { useToastContext } from '../contexts/ToastContext'
import { formatUserError } from '../utils/apiError'

const POLL_MS = 2000
const POLL_TRIES = 30

/** Opening a sleeping VM's console wakes it; `onWoken` runs once it reports running. */
export function useWakeOnOpen(vmId: string | undefined, onWoken?: () => void) {
  const toast = useToastContext()
  const woken = useRef<string | null>(null)
  const done = useRef(onWoken)
  useEffect(() => { done.current = onWoken }, [onWoken])
  useEffect(() => {
    if (!vmId || woken.current === vmId) return
    woken.current = vmId
    const wake = async () => {
      if ((await getSleepPolicy(vmId))?.desired_state !== 'sleeping') return
      toast.info('This VM was asleep — waking it.')
      try {
        await wakeVm(vmId)
      } catch (e: unknown) {
        toast.error(`Wake failed: ${formatUserError(e)}`)
        return
      }
      for (let i = 0; i < POLL_TRIES; i++) {
        await new Promise((r) => setTimeout(r, POLL_MS))
        if ((await getSleepPolicy(vmId))?.observed_state === 'running') {
          done.current?.()
          return
        }
      }
    }
    // No controller, or not a controller VM: nothing to wake.
    void wake().catch(() => {})
  }, [vmId, toast])
}
