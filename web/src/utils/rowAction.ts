// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import type { KeyboardEvent } from 'react'

/**
 * Props for a row or card that does something when clicked, so the keyboard can do it too.
 * Keys pressed on a link or control inside the row are left to that control.
 */
export function rowAction(activate: () => void) {
  return {
    tabIndex: 0,
    onClick: activate,
    onKeyDown: (e: KeyboardEvent) => {
      if (e.target !== e.currentTarget || (e.key !== 'Enter' && e.key !== ' ')) return
      e.preventDefault()
      activate()
    },
  }
}
