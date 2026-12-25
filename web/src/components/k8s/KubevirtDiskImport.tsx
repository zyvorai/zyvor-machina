// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useEffect, useState } from 'react'
import { GlassModal } from '../glass/GlassModal'
import { deleteKubevirtImport, getKubevirtDisks, postKubevirtImport, type KubevirtDisks, type KubevirtImportRequest } from '../../api/kubevirtStorage'
import { useToastContext } from '../../contexts/ToastContext'
import { formatUserError } from '../../utils/apiError'

type Props = { namespace?: string; context?: string; onClose: () => void }
type Source = KubevirtImportRequest['source']

/** Create a disk from a URL, a container image or another PVC, and watch it import. */
export default function KubevirtDiskImport({ namespace: initial, context, onClose }: Props) {
  const toast = useToastContext()
  const [namespace, setNamespace] = useState(initial ?? 'default')
  const [name, setName] = useState('')
  const [source, setSource] = useState<Source>('http')
  const [url, setUrl] = useState('')
  const [sourceNamespace, setSourceNamespace] = useState('')
  const [sourceName, setSourceName] = useState('')
  const [size, setSize] = useState('10Gi')
  const [storageClass, setStorageClass] = useState('')
  const [disks, setDisks] = useState<KubevirtDisks | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  const load = useCallback(async () => {
    try {
      setDisks(await getKubevirtDisks(namespace, context))
      setError(null)
    } catch (e: unknown) {
      setDisks(null)
      setError(formatUserError(e))
    }
  }, [namespace, context])

  useEffect(() => {
    const t = setTimeout(() => void load(), 300)
    return () => clearTimeout(t)
  }, [load])

  const running = disks?.dataVolumes.some((d) => d.phase !== 'Succeeded') ?? false
  useEffect(() => {
    if (!running) return
    const t = setInterval(() => void load(), 3000)
    return () => clearInterval(t)
  }, [running, load])

  const fromPvc = source === 'pvc'
  const ready = name.trim() && namespace.trim() && (fromPvc ? sourceName.trim() : url.trim() && size.trim())

  const submit = async () => {
    setBusy(true)
    try {
      await postKubevirtImport({
        namespace: namespace.trim(), name: name.trim(), source, context,
        url: fromPvc ? undefined : url.trim(),
        source_namespace: fromPvc ? sourceNamespace.trim() || undefined : undefined,
        source_name: fromPvc ? sourceName.trim() : undefined,
        size: size.trim() || undefined,
        storage_class: storageClass || undefined,
      })
      toast.success(`Import of ${name.trim()} started`)
      setName('')
      await load()
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    } finally {
      setBusy(false)
    }
  }

  const cancel = async (dv: string) => {
    try {
      await deleteKubevirtImport(namespace, dv, context)
      await load()
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    }
  }

  return (
    <GlassModal open onClose={onClose} title="Import disk" subtitle="CDI DataVolume">
      <div className="space-y-5 text-sm" data-testid="kubevirt-disk-import">
        <form className="grid gap-2 sm:grid-cols-2" onSubmit={(e) => { e.preventDefault(); if (ready) void submit() }}>
          <input className="input-field" aria-label="Namespace" placeholder="Namespace" value={namespace} onChange={(e) => setNamespace(e.target.value)} />
          <input className="input-field" aria-label="Disk name" placeholder="Disk name" value={name} onChange={(e) => setName(e.target.value)} />
          <select className="input-field sm:col-span-2" aria-label="Source" value={source} onChange={(e) => { const s = e.target.value as Source; setSource(s); setUrl(''); setSize(s === 'pvc' ? '' : '10Gi') }}>
            <option value="http">From a web address</option>
            <option value="registry">From a container image</option>
            <option value="pvc">Copy an existing PVC</option>
          </select>
          {fromPvc ? (
            <>
              <input className="input-field" aria-label="Source namespace" placeholder={`Source namespace (${namespace})`} value={sourceNamespace} onChange={(e) => setSourceNamespace(e.target.value)} />
              <input className="input-field" aria-label="Source PVC" placeholder="Source PVC" list="kubevirt-source-claims" value={sourceName} onChange={(e) => setSourceName(e.target.value)} />
              <datalist id="kubevirt-source-claims">
                {(!sourceNamespace || sourceNamespace === namespace) && disks?.claims.map((c) => <option key={c.name} value={c.name}>{/^\d+$/.test(c.size) ? `${(Number(c.size) / 1024 ** 3).toFixed(1)} GB` : c.size}</option>)}
              </datalist>
            </>
          ) : (
            <input className="input-field sm:col-span-2" aria-label={source === 'http' ? 'Image URL' : 'Container image'} placeholder={source === 'http' ? 'https://…/disk.qcow2' : 'quay.io/containerdisks/fedora:latest'} value={url} onChange={(e) => setUrl(e.target.value)} />
          )}
          <input className="input-field" aria-label="Disk size" placeholder={fromPvc ? 'Size (same as source)' : 'Size, e.g. 10Gi'} value={size} onChange={(e) => setSize(e.target.value)} />
          <select className="input-field" aria-label="Storage class" value={storageClass} onChange={(e) => setStorageClass(e.target.value)}>
            <option value="">Default storage class</option>
            {disks?.storageClasses.map((c) => <option key={c.name} value={c.name}>{c.name}</option>)}
          </select>
          <button type="submit" className="btn-secondary text-xs sm:col-span-2" disabled={busy || !ready}>Import</button>
        </form>

        <section>
          <h3 className="font-semibold mb-1">Imports in {namespace}</h3>
          {error ? <p className="clean-dim">{error}</p> : disks === null ? <p className="clean-dim">Loading…</p> : disks.dataVolumes.length === 0 ? <p className="clean-dim">None.</p> : (
            <ul className="space-y-2">
              {disks.dataVolumes.map((d) => (
                <li key={d.name}>
                  <div className="flex items-center justify-between gap-3">
                    <span>{d.name} <span className="clean-dim">{d.phase}{d.progress ? ` · ${d.progress}` : ''}{d.restarts > 0 ? ` · ${d.restarts} retries` : ''}</span></span>
                    {d.phase !== 'Succeeded' && <button type="button" className="clean-more" onClick={() => void cancel(d.name)}>Cancel</button>}
                  </div>
                  {d.progress && d.phase !== 'Succeeded' && <progress className="w-full" max={100} value={parseFloat(d.progress) || 0} aria-label={`${d.name} progress`} />}
                  <p className="clean-dim text-xs break-all">{d.source}{d.message ? ` — ${d.message}` : ''}</p>
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>
    </GlassModal>
  )
}
