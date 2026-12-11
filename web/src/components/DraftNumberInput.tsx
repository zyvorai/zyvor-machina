// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useRef, useState, type InputHTMLAttributes } from 'react'

type Props = Omit<InputHTMLAttributes<HTMLInputElement>, 'value' | 'onChange' | 'type'> & {
  value: number
  onValue: (n: number) => void
  /** Accept 0 as a value (default: only positive numbers). */
  allowZero?: boolean
}

/**
 * Number input that lets the field be emptied while typing. The parent only
 * receives finite numbers (positive unless `allowZero`); on blur an empty or
 * invalid draft snaps back to the last good value.
 */
export default function DraftNumberInput({ value, onValue, onBlur, onFocus, allowZero, ...rest }: Props) {
  const [draft, setDraft] = useState(String(value))
  const focused = useRef(false)
  useEffect(() => {
    // While typing, the draft wins (a parent that clamps would otherwise rewrite it mid-keystroke).
    if (focused.current) return
    setDraft((d) => (Number(d) === value ? d : String(value)))
  }, [value])
  return (
    <input
      {...rest}
      type="number"
      value={draft}
      onFocus={(e) => {
        focused.current = true
        onFocus?.(e)
      }}
      onChange={(e) => {
        setDraft(e.target.value)
        const n = Number(e.target.value)
        if (e.target.value.trim() !== '' && Number.isFinite(n) && (allowZero ? n >= 0 : n > 0)) onValue(n)
      }}
      onBlur={(e) => {
        focused.current = false
        setDraft(String(value))
        onBlur?.(e)
      }}
    />
  )
}
