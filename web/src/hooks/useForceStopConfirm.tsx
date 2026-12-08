// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useState } from 'react'
import { createPortal } from 'react-dom'
import ConfirmDialog from '../components/ConfirmDialog'

const COPY = {
  stop: {
    title: 'Force stop',
    confirmLabel: 'Force Stop',
    message: (what: string) =>
      `${what} will be powered off immediately, like pulling the plug. Unsaved data in the guest is lost. Shutdown stops a guest cleanly.`,
  },
  reboot: {
    title: 'Force reboot',
    confirmLabel: 'Force Reboot',
    message: (what: string) =>
      `${what} will be reset immediately, like pressing the reset button. Unsaved data in the guest is lost. Reboot restarts a guest cleanly.`,
  },
}

/**
 * Force stop is pulling the plug, so every button that does it asks first.
 * `ask(what, run)` opens the dialog; render `dialog` once in the component.
 */
function useForcePowerConfirm(kind: keyof typeof COPY) {
  const [pending, setPending] = useState<{ what: string; run: () => void } | null>(null)
  const copy = COPY[kind]

  const ask = (what: string, run: () => void) => setPending({ what, run })

  // Portalled above the command palette and the console view; inside the fullscreen element
  // when there is one, or it would not be painted at all.
  const dialog = pending
    ? createPortal(
        <div className="relative z-[600]">
          <ConfirmDialog
            open
            variant="warning"
            title={copy.title}
            message={copy.message(pending.what)}
            confirmLabel={copy.confirmLabel}
            onCancel={() => setPending(null)}
            onConfirm={() => {
              setPending(null)
              pending.run()
            }}
          />
        </div>,
        document.fullscreenElement ?? document.body,
      )
    : null

  return [ask, dialog] as const
}

export function useForceStopConfirm() {
  return useForcePowerConfirm('stop')
}

/** A force reboot loses unsaved guest data just like a force stop, so it asks too. */
export function useForceRebootConfirm() {
  return useForcePowerConfirm('reboot')
}
