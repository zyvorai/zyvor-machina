// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import type { LucideIcon } from 'lucide-react'
import type { ReactNode } from 'react'
import PlatformEmptyState from './PlatformEmptyState'
import { MacGlassPanel } from './mac/PlatformMacUi'

export default function GlassDataTable({
  title,
  subtitle,
  columns,
  children,
  empty,
  isEmpty,
  action,
  stackOnPhone,
}: {
  title?: string
  subtitle?: string
  columns: ReactNode
  children: ReactNode
  empty?: {
    icon?: LucideIcon
    title: string
    subtitle?: string
    action?: ReactNode
  }
  isEmpty?: boolean
  action?: ReactNode
  /** Below the `sm` breakpoint, drop the header and let rows and cells stack. The caller styles its `tr` and `td`. */
  stackOnPhone?: boolean
}) {
  if (empty && isEmpty) {
    return (
      <PlatformEmptyState
        icon={empty.icon}
        title={empty.title}
        subtitle={empty.subtitle}
        action={empty.action}
      />
    )
  }

  return (
    <MacGlassPanel title={title} subtitle={subtitle} action={action}>
      <div className="overflow-x-auto -mx-1">
        <table className={`w-full text-sm min-w-[420px] ${stackOnPhone ? 'max-sm:block max-sm:min-w-0' : ''}`} aria-label={title}>
          <thead className={`sticky top-0 z-10 bg-[var(--apple-surface-elevated)] backdrop-blur-sm ${stackOnPhone ? 'max-sm:hidden' : ''}`}>
            <tr className="text-[var(--text-muted)] border-b border-white/[0.06]">{columns}</tr>
          </thead>
          <tbody className={stackOnPhone ? 'max-sm:block' : undefined}>{children}</tbody>
        </table>
      </div>
    </MacGlassPanel>
  )
}
