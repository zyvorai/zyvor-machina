// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useEffect, useState } from 'react'
import ConfirmDialog from '../ConfirmDialog'
import {
  getKubevirtVmStorage, postKubevirtExportToken, postKubevirtStorageAction,
  type KubevirtExport, type KubevirtStorageAction, type KubevirtVmStorage,
} from '../../api/kubevirtStorage'
import { useToastContext } from '../../contexts/ToastContext'
import { formatUserError } from '../../utils/apiError'

type Props = { namespace: string; name: string; context?: string }

const settled = (s: KubevirtVmStorage) =>
  s.exports.every((e) => e.phase === 'Ready') &&
  (!s.memoryDump || s.memoryDump.phase === 'Completed' || s.memoryDump.phase === 'Failed') &&
  s.disks.every((d) => !d.resizing)

/** CDI records some sizes as plain bytes; show those in GB. */
const sizeText = (q: string | null) => (q === null ? '—' : /^\d+$/.test(q) ? `${(Number(q) / 1024 ** 3).toFixed(1)} GB` : q)

/** Disk sizes, exports and memory dump of one KubeVirt VM. */
export default function KubevirtStorage({ namespace, name, context }: Props) {
  const toast = useToastContext()
  const [data, setData] = useState<KubevirtVmStorage | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [sizes, setSizes] = useState<Record<string, string>>({})
  const [ask, setAsk] = useState<{ title: string; message: string; run: () => void } | null>(null)

  const load = useCallback(async () => {
    try {
      setData(await getKubevirtVmStorage(namespace, name, context))
      setError(null)
    } catch (e: unknown) {
      setError(formatUserError(e))
    }
  }, [namespace, name, context])

  useEffect(() => { void load() }, [load])

  const pending = data !== null && !settled(data)
  useEffect(() => {
    if (!pending) return
    const t = setInterval(() => void load(), 4000)
    return () => clearInterval(t)
  }, [pending, load])

  const run = async (body: KubevirtStorageAction, done: string) => {
    setBusy(true)
    try {
      await postKubevirtStorageAction(namespace, name, body, context)
      toast.success(done)
      await load()
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    } finally {
      setBusy(false)
    }
  }

  if (error && !data) return <p className="clean-dim">{error}</p>
  if (!data) return <p className="clean-dim">Loading storage…</p>
  const dump = data.memoryDump

  return (
    <div className="space-y-5" data-testid="kubevirt-storage">
      <section>
        <h3 className="font-semibold mb-1">Persistent disks</h3>
        {data.disks.length === 0 ? <p className="clean-dim">No persistent disks.</p> : (
          <ul>
            {data.disks.map((d) => (
              <li key={d.claim} className="flex flex-wrap items-center justify-between gap-2 py-1">
                <span>
                  {d.volume} <span className="clean-dim">{d.claim} · {d.resizing ? `${sizeText(d.capacity)}, growing to ${sizeText(d.requested)}` : sizeText(d.capacity ?? d.requested)}</span>
                </span>
                {d.expandable ? (
                  <form className="flex gap-2" onSubmit={(e) => {
                    e.preventDefault()
                    const size = sizes[d.claim]?.trim()
                    if (size) setAsk({ title: 'Expand disk', message: `Grow ${d.claim} to ${size}? A disk cannot be made smaller again. The guest may need a restart, and its filesystem may need growing.`, run: () => void run({ action: 'expand', claim: d.claim, size }, `Expanding ${d.claim}`) })
                  }}>
                    <input className="input-field w-28" aria-label={`New size for ${d.volume}`} placeholder="e.g. 20Gi" value={sizes[d.claim] ?? ''} onChange={(e) => setSizes({ ...sizes, [d.claim]: e.target.value })} />
                    <button type="submit" className="btn-secondary text-xs" disabled={busy || !sizes[d.claim]?.trim()}>Expand</button>
                  </form>
                ) : <span className="clean-dim">cannot be expanded on this storage</span>}
              </li>
            ))}
          </ul>
        )}
      </section>

      <section>
        <div className="flex items-center justify-between gap-3">
          <h3 className="font-semibold">Export</h3>
          <button type="button" className="btn-secondary text-xs" disabled={busy} onClick={() => void run({ action: 'export' }, 'Export created')}>Export VM disks</button>
        </div>
        {data.exportError ? <p className="clean-dim">{data.exportError}</p> : data.exports.length === 0 ? (
          <p className="clean-dim">None. Stop the VM to export its disks. An export is removed after 2 hours.</p>
        ) : (
          <ul className="space-y-3">
            {data.exports.map((x) => (
              <ExportItem key={x.name} item={x} namespace={namespace} context={context} busy={busy}
                onDelete={() => void run({ action: 'delete_export', export: x.name }, 'Export removed')} />
            ))}
          </ul>
        )}
      </section>

      <section>
        <div className="flex items-center justify-between gap-3">
          <h3 className="font-semibold">Memory dump</h3>
          {dump ? (
            <span className="flex gap-2">
              <button type="button" className="btn-secondary text-xs" disabled={busy || dump.phase !== 'Completed'} onClick={() => void run({ action: 'export', claim: dump.claim }, 'Export created')}>Export dump</button>
              <button type="button" className="btn-secondary text-xs" disabled={busy} onClick={() => setAsk({ title: 'Remove memory dump', message: 'Deletes the dump and the disk that holds it.', run: () => void run({ action: 'remove_memory_dump' }, 'Memory dump removed') })}>Remove</button>
            </span>
          ) : (
            <button type="button" className="btn-secondary text-xs" disabled={busy} onClick={() => setAsk({ title: 'Take memory dump', message: "Writes the running VM's memory to a new disk. It contains whatever is in memory, including passwords and keys.", run: () => void run({ action: 'memory_dump' }, 'Memory dump requested') })}>Take memory dump</button>
          )}
        </div>
        {dump && <p className="clean-dim">{dump.phase ?? 'Pending'} · {dump.file ?? dump.claim}{dump.message ? ` · ${dump.message}` : ''}</p>}
      </section>
      <ConfirmDialog open={ask !== null} title={ask?.title ?? ''} message={ask?.message ?? ''} confirmLabel={ask?.title ?? 'OK'} onCancel={() => setAsk(null)} onConfirm={() => { const go = ask?.run; setAsk(null); go?.() }} />
    </div>
  )
}

type ItemProps = { item: KubevirtExport; namespace: string; context?: string; busy: boolean; onDelete: () => void }

function ExportItem({ item, namespace, context, busy, onDelete }: ItemProps) {
  const toast = useToastContext()
  const [token, setToken] = useState<string | null>(null)
  const links = item.external.length ? item.external : item.internal
  const inCluster = item.external.length === 0 && item.internal.length > 0
  const first = inCluster ? new URL(item.internal[0].url) : null
  const port = first?.port || '443'

  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text)
      toast.success('Copied')
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    }
  }
  const reveal = async () => {
    try {
      setToken((await postKubevirtExportToken(namespace, item.name, context)).token)
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    }
  }

  return (
    <li>
      <div className="flex items-center justify-between gap-3">
        <span>{item.name} <span className="clean-dim">{item.phase}{item.expires ? ` · until ${new Date(item.expires).toLocaleTimeString()}` : ''}</span></span>
        <span className="flex gap-2">
          {item.phase === 'Ready' && (token === null
            ? <button type="button" className="clean-more" onClick={() => void reveal()}>Show token</button>
            : <button type="button" className="clean-more" onClick={() => setToken(null)}>Hide token</button>)}
          <button type="button" className="clean-more" disabled={busy} onClick={onDelete}>Delete</button>
        </span>
      </div>
      {item.phase !== 'Ready' && item.message && <p className="clean-dim">{item.message}</p>}
      {token !== null && (
        <div className="flex items-center gap-2">
          <code className="break-all text-xs" data-testid="export-token">{token}</code>
          <button type="button" className="clean-more" onClick={() => void copy(token)}>Copy</button>
        </div>
      )}
      <ul>
        {links.map((l) => (
          <li key={l.url} className="flex items-center justify-between gap-2">
            <span className="break-all text-xs">{l.volume} ({l.format}) <span className="clean-dim">{l.url}</span></span>
            <button type="button" className="clean-more" onClick={() => void copy(l.url)}>Copy</button>
          </li>
        ))}
      </ul>
      {inCluster && (
        <div className="clean-dim text-xs space-y-1">
          <p>These links work inside the cluster only. From your machine, forward the port, save the certificate and send the token in a header:</p>
          <pre className="whitespace-pre-wrap break-all">{`kubectl port-forward -n ${namespace} service/virt-export-${item.name} 18443:${port}
curl --cacert export-ca.pem --connect-to ${first?.hostname}:${port}:127.0.0.1:18443 -H "x-kubevirt-export-token: $TOKEN" -o ${first?.pathname.split('/').pop()} ${item.internal[0].url}`}</pre>
          {item.ca && <button type="button" className="clean-more" onClick={() => void copy(item.ca!)}>Copy certificate</button>}
        </div>
      )}
    </li>
  )
}
