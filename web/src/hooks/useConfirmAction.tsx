// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useState, type ReactNode } from 'react'
import ConfirmDialog from '../components/ConfirmDialog'

export type ConfirmRequest = {
  title: string
  message: string
  confirmLabel: string
  run: () => unknown
}

/**
 * Ask before an action that destroys or overwrites something.
 * Render `dialog` once and call `ask` from the button instead of running the action.
 */
export function useConfirmAction(): [(request: ConfirmRequest) => void, ReactNode] {
  const [pending, setPending] = useState<ConfirmRequest | null>(null)
  const dialog = (
    <ConfirmDialog
      open={pending !== null}
      title={pending?.title ?? ''}
      message={pending?.message ?? ''}
      confirmLabel={pending?.confirmLabel}
      onCancel={() => setPending(null)}
      onConfirm={() => {
        const request = pending
        setPending(null)
        void request?.run()
      }}
    />
  )
  return [setPending, dialog]
}
