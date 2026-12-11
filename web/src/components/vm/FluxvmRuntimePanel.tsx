// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useEffect, useState } from 'react'
import { Gauge, Snowflake } from 'lucide-react'
import {
  discardFluxvmHibernation, freezeFluxvmVm, getFluxvmFrozen, hibernateFluxvmVm, killFluxvmVm,
  setFluxvmResources, startFluxvmFromSnapshot, thawFluxvmVm,
} from '../../api/vm'
import { fluxvmRuntimeError } from '../../utils/fluxvmRuntimeError'
import { buildResourcePatch, emptyResourceForm, type ResourceForm } from '../../utils/fluxvmResources'
import { useToastContext } from '../../contexts/ToastContext'
import { useConfirmAction } from '../../hooks/useConfirmAction'

type Props = {
  name: string
  /** Hibernate needs QEMU; freeze, kill and limits work on every engine. */
  qemu: boolean
  state: string
  /** Snapshot tags, for "start from snapshot" on a stopped machine. */
  snapTags: string[]
  onChanged: () => void
}

const section = 'tahoe-glass-card p-5 space-y-3'
const heading = 'text-sm font-semibold text-[var(--text-primary)] flex items-center gap-2'
const hint = 'text-xs text-[var(--text-muted)]'
const label = 'block text-xs text-[var(--text-muted)] mb-1'

/** FluxVM runtime controls: freeze/thaw, hibernate, kill, start from snapshot, cgroup limits. */
export default function FluxvmRuntimePanel({ name, qemu, state, snapTags, onChanged }: Props) {
  const toast = useToastContext()
  const [ask, confirmDialog] = useConfirmAction()
  const running = state === 'running'
  const [busy, setBusy] = useState<string | null>(null)
  const [frozen, setFrozen] = useState(false)
  const [tag, setTag] = useState('')
  const [form, setForm] = useState<ResourceForm>(emptyResourceForm)
  const [formError, setFormError] = useState('')

  const loadFrozen = useCallback(async () => {
    if (!running) {
      setFrozen(false)
      return
    }
    try {
      setFrozen((await getFluxvmFrozen(name)).frozen === true)
    } catch {
      setFrozen(false)
    }
  }, [name, running])

  useEffect(() => {
    void loadFrozen()
  }, [loadFrozen])

  useEffect(() => {
    if (!tag || !snapTags.includes(tag)) setTag(snapTags[0] ?? '')
  }, [snapTags, tag])

  const run = async (key: string, fn: () => Promise<unknown>, ok: string) => {
    setBusy(key)
    try {
      await fn()
      toast.success(ok)
      onChanged()
      await loadFrozen()
    } catch (e: unknown) {
      toast.error(fluxvmRuntimeError(e))
    } finally {
      setBusy(null)
    }
  }

  const setField = (k: keyof ResourceForm) => (e: React.ChangeEvent<HTMLInputElement>) => {
    setForm((f) => ({ ...f, [k]: e.target.value }))
    setFormError('')
  }

  const applyLimits = () => {
    const built = buildResourcePatch(form)
    if ('error' in built) {
      setFormError(built.error)
      return
    }
    void run('limits', () => setFluxvmResources(name, built.patch).then(() => setForm(emptyResourceForm)), 'Limits applied')
  }

  return (
    <div className="space-y-4" data-testid="fluxvm-runtime-panel">
      <div className={section}>
        <h3 className={heading}><Snowflake className="w-4 h-4" /> Runtime</h3>
        <p className={hint}>
          Freeze stops every process of the machine at the kernel level, even if its control socket does not answer
          (Pause is the gentle version). Kill ends it at once with no guest shutdown; use Stop when you can.
          {qemu ? ' Hibernate saves memory and device state, then stops; the next Start resumes.' : ''}
        </p>
        <div className="flex items-center gap-2 flex-wrap">
          {frozen ? (
            <button type="button" className="btn-secondary text-sm disabled:opacity-50" disabled={busy !== null}
              onClick={() => run('thaw', () => thawFluxvmVm(name), 'Thawed')}>Thaw</button>
          ) : (
            <button type="button" className="btn-secondary text-sm disabled:opacity-50" disabled={busy !== null || !running}
              title={running ? undefined : 'The machine is not running'}
              onClick={() => run('freeze', () => freezeFluxvmVm(name), 'Frozen')}>Freeze</button>
          )}
          {qemu && (
            <button type="button" className="btn-secondary text-sm disabled:opacity-50" disabled={busy !== null || !running}
              title={running ? undefined : 'The machine is not running'}
              onClick={() => run('hibernate', () => hibernateFluxvmVm(name), 'Hibernated')}>Hibernate</button>
          )}
          {qemu && (
            <button type="button" className="btn-ghost text-sm disabled:opacity-50" disabled={busy !== null || running}
              title={running ? 'Only a stopped machine has saved state' : undefined}
              onClick={() => ask({
                title: 'Discard saved state?',
                message: 'The hibernation file is deleted and the next start boots from disk. Anything in memory at hibernation is lost.',
                confirmLabel: 'Discard',
                run: () => run('discard', () => discardFluxvmHibernation(name), 'Saved state discarded'),
              })}>Discard saved state</button>
          )}
          <button type="button" className="btn-ghost text-sm disabled:opacity-50" style={running ? { color: '#d70015' } : undefined} disabled={busy !== null || !running}
            onClick={() => ask({
              title: `Kill ${name}?`,
              message: 'The machine is ended at once, with no shutdown. Unsaved data in the guest is lost and its disk may need a repair.',
              confirmLabel: 'Kill',
              run: () => run('kill', () => killFluxvmVm(name), 'Killed'),
            })}>Kill</button>
        </div>
        {frozen && <p className={hint} role="status">Frozen: the machine does not run until you thaw it.</p>}

        {!running && snapTags.length > 0 && (
          <div className="flex items-end gap-3 flex-wrap pt-1">
            <div>
              <label htmlFor="fx-start-snap" className={label}>Start from snapshot</label>
              <select id="fx-start-snap" value={tag} onChange={(e) => setTag(e.target.value)} className="input-field w-48 text-sm">
                {snapTags.map((t) => <option key={t} value={t}>{t}</option>)}
              </select>
            </div>
            <button type="button" className="btn-secondary text-sm disabled:opacity-50" disabled={busy !== null || !tag}
              onClick={() => run('start-snap', () => startFluxvmFromSnapshot(name, tag), `Started from ${tag}`)}>Start</button>
          </div>
        )}
      </div>

      <div className={section}>
        <h3 className={heading}><Gauge className="w-4 h-4" /> Resource limits</h3>
        <p className={hint}>
          Host-side limits on the running machine (cgroup v2). Only the boxes you fill in change; the rest stay as they are. A memory limit below what the machine is using gets it killed.
        </p>
        <div className="flex items-end gap-3 flex-wrap">
          <div>
            <label htmlFor="fx-lim-cpu" className={label}>CPU quota (% of one core)</label>
            <input id="fx-lim-cpu" inputMode="numeric" value={form.cpuQuotaPercent} onChange={setField('cpuQuotaPercent')} className="input-field w-36 text-sm" placeholder="150" />
          </div>
          <div>
            <label htmlFor="fx-lim-mem" className={label}>Memory limit (MiB)</label>
            <input id="fx-lim-mem" inputMode="numeric" value={form.memoryMaxMiB} onChange={setField('memoryMaxMiB')} className="input-field w-32 text-sm" placeholder="2048" />
          </div>
          <div>
            <label htmlFor="fx-lim-io" className={label}>I/O weight (1-10000)</label>
            <input id="fx-lim-io" inputMode="numeric" value={form.ioWeight} onChange={setField('ioWeight')} className="input-field w-32 text-sm" placeholder="100" />
          </div>
          <div>
            <label htmlFor="fx-lim-pids" className={label}>Max processes</label>
            <input id="fx-lim-pids" inputMode="numeric" value={form.pidsMax} onChange={setField('pidsMax')} className="input-field w-28 text-sm" placeholder="4096" />
          </div>
          <div>
            <label htmlFor="fx-lim-cpuset" className={label}>Pin to host CPUs</label>
            <input id="fx-lim-cpuset" value={form.cpuset} onChange={setField('cpuset')} className="input-field w-32 text-sm" placeholder="0-3" />
          </div>
          <button type="button" className="btn-secondary text-sm disabled:opacity-50" disabled={busy !== null || !running} onClick={applyLimits}>Apply</button>
        </div>
        {formError && <p role="alert" className="text-xs text-[#d70015]">{formError}</p>}
        {!running && <p className={hint}>Start the machine to change its limits.</p>}
      </div>
      {confirmDialog}
    </div>
  )
}
