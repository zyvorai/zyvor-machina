// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useState } from 'react'
import { convertVmSpiceToVnc } from '../../api/platform'
import { convertGraphicsSpiceToVnc } from '../../api/vm'
import { formatUserError } from '../../utils/apiError'
import ConfirmDialog from '../../components/ConfirmDialog'
import { getClassicConsoleHubPlan } from '../../api/vm'

type Props = {
  vmName: string
  connection?: string
  platformVmId?: string | null
  usePlatformApi?: boolean
  onSuccess: () => void
  onError: (message: string) => void
}

export default function ClassicVmSpiceToVncButton({
  vmName,
  connection,
  platformVmId,
  usePlatformApi,
  onSuccess,
  onError,
}: Props) {
  const [confirm, setConfirm] = useState(false)
  // Only a guest that actually uses SPICE has anything to convert.
  const [hasSpice, setHasSpice] = useState(false)

  useEffect(() => {
    let cancelled = false
    getClassicConsoleHubPlan(vmName, connection)
      .then((plan) => {
        if (!cancelled) setHasSpice(plan.native.console_type === 'spice' || plan.protocols.includes('spice'))
      })
      .catch(() => { if (!cancelled) setHasSpice(false) })
    return () => { cancelled = true }
  }, [vmName, connection])

  const run = () => {
    const task =
      usePlatformApi && platformVmId
        ? convertVmSpiceToVnc(platformVmId)
        : convertGraphicsSpiceToVnc(vmName, connection)
    void task
      .then(() => { onSuccess() })
      .catch((e: unknown) => onError(formatUserError(e)))
  }

  if (!hasSpice) return null

  return (
    <>
      <ConfirmDialog
        open={confirm}
        title="Convert SPICE to VNC"
        message="Convert SPICE graphics to VNC? The guest may briefly lose display."
        confirmLabel="Convert"
        variant="warning"
        onCancel={() => setConfirm(false)}
        onConfirm={() => { setConfirm(false); run() }}
      />
      <button
        type="button"
        title="virt-xml --convert-to-vnc (requires virt-xml on host; may change live graphics)"
        className="px-3 py-1.5 bg-[var(--apple-fill-tertiary)] hover:bg-[var(--surface-hover)] border border-[var(--apple-hairline)] rounded-lg text-sm transition flex items-center gap-1 text-[var(--text-secondary)]"
        onClick={() => setConfirm(true)}
        data-testid="classic-spice-to-vnc"
      >
        SPICE→VNC
      </button>
    </>
  )
}
