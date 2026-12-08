// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useRef, type ReactNode } from 'react'
import { useFocusTrap } from '../hooks/useFocusTrap'

/**
 * The dimmed layer behind a hand-built dialog: names it for screen readers, keeps Tab inside it,
 * closes on Escape or an outside click, and returns focus afterwards.
 */
export default function ModalBackdrop({
  label,
  onClose,
  className = 'fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm',
  children,
}: {
  label: string
  onClose: () => void
  className?: string
  children: ReactNode
}) {
  const ref = useRef<HTMLDivElement>(null)
  useFocusTrap(ref, true, onClose)
  return (
    <div ref={ref} role="dialog" aria-modal="true" aria-label={label} className={className} onClick={onClose}>
      {children}
    </div>
  )
}
