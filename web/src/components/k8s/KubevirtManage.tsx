// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useEffect, useState } from 'react'
import { GlassModal } from '../glass/GlassModal'
import ConfirmDialog from '../ConfirmDialog'
import KubevirtConfig from './KubevirtConfig'
import KubevirtStorage from './KubevirtStorage'
import KubevirtHardware from './KubevirtHardware'
import { getK8sKubevirtGuest, postK8sKubevirtAction, type KubevirtAction, type KubevirtGuest } from '../../api/k8s'
import { useToastContext } from '../../contexts/ToastContext'
import { formatUserError } from '../../utils/apiError'

const POWER: Array<{ action: KubevirtAction; label: string; confirm?: string }> = [
  { action: 'pause', label: 'Pause' },
  { action: 'unpause', label: 'Resume' },
  { action: 'softreboot', label: 'Soft reboot', confirm: 'The guest restarts and anything running in it is interrupted.' },
  { action: 'freeze', label: 'Freeze disks', confirm: 'The guest cannot write to disk until you unfreeze it, or for 5 minutes. It needs the guest agent.' },
  { action: 'unfreeze', label: 'Unfreeze' },
  { action: 'migrate', label: 'Live migrate', confirm: 'Moves the running VM to another node. It needs a second node and shared storage.' },
]

const gib = (bytes?: number) => (bytes === undefined ? '—' : `${(bytes / 1024 ** 3).toFixed(1)} GB`)

type Props = { namespace: string; name: string; context?: string; onClose: () => void }

/** Actions, guest-agent details and snapshots for one KubeVirt VM. */
export default function KubevirtManage({ namespace, name, context, onClose }: Props) {
  const toast = useToastContext()
  const [guest, setGuest] = useState<KubevirtGuest | null>(null)
  const [busy, setBusy] = useState(false)
  const [cloneName, setCloneName] = useState('')
  const [ask, setAsk] = useState<{ title: string; message: string; run: () => void } | null>(null)

  const load = useCallback(async () => {
    try {
      setGuest(await getK8sKubevirtGuest(namespace, name, context))
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    }
  }, [namespace, name, context, toast])

  useEffect(() => { void load() }, [load])

  const run = async (action: KubevirtAction, label: string, target?: string) => {
    setBusy(true)
    try {
      await postK8sKubevirtAction(namespace, name, action, target, context)
      toast.success(`${label} requested for ${name}`)
      await load()
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    } finally {
      setBusy(false)
    }
  }
  const confirmed = (title: string, message: string, go: () => void) => setAsk({ title, message, run: go })
  const os = guest?.info?.os

  return (
    <GlassModal open onClose={onClose} title={name} subtitle={namespace}>
      <div className="space-y-5 text-sm" data-testid="kubevirt-manage">

        <div className="flex flex-wrap gap-2">
          {POWER.map((p) => (
            <button key={p.action} type="button" className="btn-secondary text-xs" disabled={busy}
              onClick={() => (p.confirm ? confirmed(p.label, p.confirm, () => void run(p.action, p.label)) : void run(p.action, p.label))}>
              {p.label}
            </button>
          ))}
        </div>

        <KubevirtHardware namespace={namespace} name={name} context={context} />

        <section>
          <h3 className="font-semibold mb-1">Guest</h3>
          {guest === null ? <p className="clean-dim">Loading…</p> : !os ? <p className="clean-dim">No guest agent answering. Install qemu-guest-agent in the VM to see its details.</p> : (
            <>
              <p>{os.prettyName ?? os.name} <span className="clean-dim">· {guest.info?.hostname ?? '—'} · kernel {os.kernelRelease ?? '—'}</span></p>
              <p className="clean-dim">Signed in: {guest.users.length ? guest.users.map((u) => u.userName).join(', ') : 'nobody'}</p>
              <ul>
                {guest.filesystems.map((f) => (
                  <li key={f.mountPoint} className="flex justify-between gap-3"><span>{f.mountPoint} <span className="clean-dim">{f.fileSystemType}</span></span><span className="clean-dim">{gib(f.usedBytes)} of {gib(f.totalBytes)}</span></li>
                ))}
              </ul>
            </>
          )}
        </section>

        <section>
          <div className="flex items-center justify-between gap-3">
            <h3 className="font-semibold">Snapshots</h3>
            <button type="button" className="btn-secondary text-xs" disabled={busy} onClick={() => void run('snapshot', 'Snapshot')}>Take snapshot</button>
          </div>
          {guest?.snapshots.length === 0 ? <p className="clean-dim">None yet.</p> : (
            <ul>
              {guest?.snapshots.map((s) => (
                <li key={s.name} className="flex items-center justify-between gap-3 py-1">
                  <span>{s.name} <span className="clean-dim">{s.ready ? '' : '(not ready)'}</span></span>
                  <span className="flex gap-2">
                    <button type="button" className="clean-more" disabled={busy || !s.ready} onClick={() => confirmed('Restore snapshot', `Replace ${name}'s disks with ${s.name}? The VM must be stopped. Changes since the snapshot are lost.`, () => void run('restore', 'Restore', s.name))}>Restore</button>
                    <button type="button" className="clean-more" disabled={busy} onClick={() => confirmed('Delete snapshot', `Delete ${s.name}? This cannot be undone.`, () => void run('delete_snapshot', 'Delete snapshot', s.name))}>Delete</button>
                  </span>
                </li>
              ))}
            </ul>
          )}
        </section>

        <KubevirtStorage namespace={namespace} name={name} context={context} />

        <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); if (cloneName.trim()) void run('clone', 'Clone', cloneName.trim()) }}>
          <input className="input-field flex-1" aria-label="New VM name" placeholder="New VM name" value={cloneName} onChange={(e) => setCloneName(e.target.value)} />
          <button type="submit" className="btn-secondary text-xs" disabled={busy || !cloneName.trim()}>Clone</button>
        </form>

        <KubevirtConfig namespace={namespace} name={name} context={context} />
      </div>
      <ConfirmDialog open={ask !== null} title={ask?.title ?? ''} message={ask?.message ?? ''} confirmLabel={ask?.title ?? 'OK'} onCancel={() => setAsk(null)} onConfirm={() => { const go = ask?.run; setAsk(null); go?.() }} />
    </GlassModal>
  )
}
