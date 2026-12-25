// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useEffect, useState } from 'react'
import { Loader2, Stethoscope, Undo2 } from 'lucide-react'
import { diagnoseVm, listUndo, undoChange, type Diagnosis, type UndoEntry } from '../../api/vmAssist'
import { useToastContext } from '../../contexts/ToastContext'
import { formatUserError } from '../../utils/apiError'
import ConfirmDialog from '../ConfirmDialog'

const CARD = 'rounded-2xl border border-[var(--apple-hairline)] bg-[var(--apple-surface)] p-4 space-y-3'
const REFRESH_MS = 15_000

function when(at: string): string {
  const t = new Date(at.includes('T') ? at : `${at.replace(' ', 'T')}Z`)
  return Number.isNaN(t.getTime()) ? at : t.toLocaleString([], { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' })
}

function Why({ vmId }: { vmId: string }) {
  const toast = useToastContext()
  const [busy, setBusy] = useState(false)
  const [result, setResult] = useState<Diagnosis | null>(null)

  const run = async () => {
    setBusy(true)
    try {
      const d = await diagnoseVm(vmId)
      if (!Array.isArray(d?.causes)) throw new Error('The server did not return a diagnosis')
      setResult(d)
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    } finally {
      setBusy(false)
    }
  }

  return (
    <section className={CARD} aria-label="Why is this VM unhealthy?">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="flex items-center gap-2 text-sm font-medium text-[var(--text-primary)]">
          <Stethoscope className="h-4 w-4" /> Why is this VM unhealthy?
        </h2>
        <button type="button" className="btn-secondary text-sm inline-flex items-center gap-2" disabled={busy} onClick={() => void run()}>
          {busy ? <Loader2 className="h-4 w-4 animate-spin" /> : null}
          {busy ? 'Checking…' : result ? 'Check again' : 'Check now'}
        </button>
      </div>
      {result ? (
        <div className="space-y-3" role="status">
          <p className="text-base font-semibold text-[var(--text-primary)]" data-verdict={result.verdict}>{result.headline}</p>
          {result.causes.map((c, i) => (
            <div key={`${c.title}-${i}`} className="rounded-xl border border-[var(--apple-hairline)] p-3 text-sm">
              <p className="font-medium text-[var(--text-primary)]">
                <span className={c.severity === 'critical' ? 'text-red-500' : 'text-amber-500'}>{c.severity === 'critical' ? 'Critical' : 'Warning'}</span> · {c.title}
              </p>
              <p className="mt-1 text-[var(--text-secondary)]">{c.explanation}</p>
              <p className="mt-1 text-[var(--text-secondary)]">Try: {c.fix}</p>
              <p className="mt-1 text-xs text-[var(--text-muted)]">Seen: {c.evidence.join(' · ')}</p>
            </div>
          ))}
          {result.missing.map((m) => (
            <p key={m} className="text-xs text-amber-500">Not checked: {m}</p>
          ))}
          <p className="text-xs text-[var(--text-muted)]">Looked at: {result.checked.join(', ')}.</p>
        </div>
      ) : null}
    </section>
  )
}

function Undo({ vmId, onChanged }: { vmId: string; onChanged?: () => void }) {
  const toast = useToastContext()
  const [entries, setEntries] = useState<UndoEntry[]>([])
  const [asking, setAsking] = useState<UndoEntry | null>(null)

  const load = useCallback(async () => {
    try {
      const rows = await listUndo(vmId)
      // Anything that is not an undo entry is dropped rather than rendered.
      setEntries((Array.isArray(rows) ? rows : []).filter((r) => typeof r?.summary === 'string' && typeof r?.created_at === 'string'))
    } catch {
      setEntries([])
    }
  }, [vmId])

  // Entries appear when a queued change runs, so keep looking.
  useEffect(() => {
    void load()
    const timer = window.setInterval(() => void load(), REFRESH_MS)
    return () => window.clearInterval(timer)
  }, [load])

  if (entries.length === 0) return null

  const undo = async (entry: UndoEntry) => {
    setAsking(null)
    try {
      await undoChange(vmId, entry.id)
      toast.success('Undo queued')
      onChanged?.()
      window.setTimeout(() => void load(), 4000)
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    }
  }

  return (
    <section className={CARD} aria-label="Recent changes">
      <h2 className="flex items-center gap-2 text-sm font-medium text-[var(--text-primary)]">
        <Undo2 className="h-4 w-4" /> Recent changes
      </h2>
      <ul className="divide-y divide-[var(--apple-hairline)] text-sm">
        {entries.map((e) => (
          <li key={e.id} className="flex flex-wrap items-center justify-between gap-2 py-2">
            <span className="text-[var(--text-primary)]">
              {e.summary} <span className="text-xs text-[var(--text-muted)]">{when(e.created_at)}</span>
              {e.reason ? <span className="block text-xs text-[var(--text-muted)]">Can't be undone: {e.reason}</span> : null}
            </span>
            {e.undoable ? (
              <button type="button" className="btn-secondary text-xs" onClick={() => setAsking(e)}>Undo</button>
            ) : e.used_at ? (
              <span className="text-xs text-[var(--text-muted)]">Undone</span>
            ) : null}
          </li>
        ))}
      </ul>
      <ConfirmDialog
        open={!!asking}
        title="Undo this change"
        message={
          asking
            ? asking.discards_data
              ? `Undo "${asking.summary}"? The VM goes back to the safety snapshot taken just before it. Anything written since then is lost.`
              : `Undo "${asking.summary}"?${asking.action === 'vm.resize' ? ' If the running guest cannot release CPUs or memory, this takes effect at its next restart.' : ''}`
            : ''
        }
        confirmLabel="Undo"
        onCancel={() => setAsking(null)}
        onConfirm={() => { if (asking) void undo(asking) }}
      />
    </section>
  )
}

/** "Why is this VM unhealthy?" and the list of changes that can be undone. */
export default function VmAssist({ vmId, onChanged }: { vmId: string; onChanged?: () => void }) {
  return (
    <div className="space-y-3">
      <Why vmId={vmId} />
      <Undo vmId={vmId} onChanged={onChanged} />
    </div>
  )
}
