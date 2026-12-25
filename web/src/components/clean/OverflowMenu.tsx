// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useRef, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { MoreHorizontal } from 'lucide-react'

/**
 * Button with a small action menu. The panel is portalled to <body> and fixed, so
 * scrolling table wrappers cannot clip it.
 */
export default function OverflowMenu({
  label,
  text,
  disabled,
  children,
}: {
  /** Accessible name of the trigger. */
  label: string
  /** Visible trigger text; without it the trigger is a "more" icon. */
  text?: ReactNode
  disabled?: boolean
  children: ReactNode
}) {
  const [pos, setPos] = useState<{ top: number; right: number } | null>(null)
  const button = useRef<HTMLButtonElement>(null)
  const panel = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!pos) return
    panel.current?.querySelector<HTMLElement>('button')?.focus()
    const close = () => setPos(null)
    const outside = (e: MouseEvent) => {
      const t = e.target as Node
      if (!panel.current?.contains(t) && !button.current?.contains(t)) close()
    }
    // The panel lives at the end of <body>: tabbing past either end returns to the trigger.
    const keys = (e: KeyboardEvent) => {
      if (e.key === 'Tab') {
        const items = [...(panel.current?.querySelectorAll<HTMLElement>('button') ?? [])]
        if (document.activeElement !== items[e.shiftKey ? 0 : items.length - 1]) return
        e.preventDefault()
      } else if (e.key !== 'Escape') return
      close()
      button.current?.focus()
    }
    const scroll = (e: Event) => {
      if (!panel.current?.contains(e.target as Node)) close()
    }
    document.addEventListener('mousedown', outside)
    document.addEventListener('keydown', keys)
    window.addEventListener('resize', close)
    window.addEventListener('scroll', scroll, true)
    return () => {
      document.removeEventListener('mousedown', outside)
      document.removeEventListener('keydown', keys)
      window.removeEventListener('resize', close)
      window.removeEventListener('scroll', scroll, true)
    }
  }, [pos])

  return (
    <>
      <button
        ref={button}
        type="button"
        className="btn-secondary text-sm inline-flex items-center gap-1.5 disabled:opacity-40"
        aria-label={label}
        aria-haspopup="true"
        aria-expanded={pos !== null}
        disabled={disabled}
        onClick={() => {
          const r = button.current!.getBoundingClientRect()
          setPos(pos ? null : { top: r.bottom + 6, right: Math.max(8, window.innerWidth - r.right) })
        }}
      >
        {text ?? <MoreHorizontal className="w-4 h-4" />}
      </button>
      {pos
        ? createPortal(
            <div
              ref={panel}
              className="clean-menu-panel"
              style={{ position: 'fixed', top: pos.top, right: pos.right, zIndex: 60 }}
              onClick={() => {
                setPos(null)
                button.current?.focus()
              }}
            >
              {children}
            </div>,
            document.body,
          )
        : null}
    </>
  )
}
