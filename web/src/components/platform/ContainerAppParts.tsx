// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// Shared by the Container Apps list and detail pages.

import { useCallback, useEffect, useRef, useState } from 'react'
import type { ContainerApp } from '../../api/apps'
import { isPlatformNotConfigured } from '../../api/platform'
import { formatUserError } from '../../utils/apiError'
import { statusBadgeClasses, statusSurfaceClasses } from '../../utils/semanticColors'

const REFRESH_MS = 10_000

/**
 * Loads now and every 10 s. A failed refresh keeps the last answer on screen beside the error,
 * and an answer for a previous `fetcher` is dropped.
 */
export function usePolled<T>(fetcher: () => Promise<T>) {
  const [state, setState] = useState<{ data: T | null; error: string | null; loading: boolean }>({
    data: null,
    error: null,
    loading: true,
  })
  const latest = useRef(0)
  const stopped = useRef(false)
  const pending = useRef(false)

  const load = useCallback(async () => {
    const seq = ++latest.current
    pending.current = true
    try {
      const data = await fetcher()
      if (seq === latest.current) setState({ data, error: null, loading: false })
    } catch (e: unknown) {
      if (seq !== latest.current) return
      // No controller on this host: asking again will not change the answer.
      if (isPlatformNotConfigured(e)) stopped.current = true
      setState((s) => ({ data: s.data, error: formatUserError(e), loading: false }))
    } finally {
      if (seq === latest.current) pending.current = false
    }
  }, [fetcher])

  useEffect(() => {
    stopped.current = false
    setState({ data: null, error: null, loading: true })
    void load()
    // A tick is skipped while a request is out: starting another would discard the slower answer for good.
    const timer = setInterval(() => { if (!stopped.current && !pending.current) void load() }, REFRESH_MS)
    return () => {
      clearInterval(timer)
      latest.current += 1
    }
  }, [load])

  return { ...state, reload: load }
}

/** "host-a ×2, host-b" — where an app's copies are. */
export function placementSummary(app: ContainerApp): string {
  const counts = new Map<string, number>()
  for (const c of app.copies) {
    const host = c.host || 'unknown host'
    counts.set(host, (counts.get(host) ?? 0) + 1)
  }
  return [...counts]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([host, n]) => (n > 1 ? `${host} ×${n}` : host))
    .join(', ')
}

export function copyTone(state: string): 'ok' | 'warn' | 'error' | 'neutral' {
  if (state === 'running') return 'ok'
  if (state === 'failed' || state === 'exited' || state === 'dead') return 'error'
  if (state === 'pending' || state === 'restarting' || state === 'unknown') return 'warn'
  return 'neutral'
}

/**
 * A cell of a `stackOnPhone` table: on a narrow screen it becomes a line under its `data-label`.
 * `!` because main.css forces `table-cell` on the third column onwards of scrolling tables.
 */
export const appCell =
  'p-3 max-sm:block! max-sm:py-1 max-sm:border-0! max-sm:text-left max-sm:before:block max-sm:before:font-sans max-sm:before:text-xs '
  + 'max-sm:before:text-[var(--text-muted)] max-sm:before:content-[attr(data-label)]'

export const appRow = 'border-b border-white/[0.04] align-top max-sm:block max-sm:py-2'

export function CopyCount({ app }: { app: ContainerApp }) {
  const tone = app.running === app.replicas ? 'ok' : 'warn'
  return (
    <span className={`px-2 py-0.5 rounded-full text-xs tabular-nums ${statusBadgeClasses(tone)}`}>
      {app.running} / {app.replicas} running
    </span>
  )
}

export function ExperimentalNotice() {
  return (
    <div role="note" className={`rounded-xl px-4 py-3 text-sm ${statusSurfaceClasses('warn')}`}>
      <strong className="font-semibold">Experimental.</strong> Only the basics of container apps have been tried, on one
      real host. Copies cannot reach each other by name, nothing is published on the network and there are no volumes.
      Do not rely on this for anything that must stay up, or must never run twice.
    </div>
  )
}

export const deleteMessage = (app: { project: string; name: string }) =>
  `Delete app "${app.name}" in project "${app.project}"? Its containers are removed at the controller's next check, `
  + 'and anything written inside them is lost.'
