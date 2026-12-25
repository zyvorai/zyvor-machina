// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useEffect, useState } from 'react'
import ConfirmDialog from '../ConfirmDialog'
import { getKubevirtHardware, postKubevirtHardware, type KubevirtChoice, type KubevirtHardwareChange, type KubevirtHardwareInfo } from '../../api/kubevirtHardware'
import { useToastContext } from '../../contexts/ToastContext'
import { formatUserError } from '../../utils/apiError'

type Props = { namespace: string; name: string; context?: string }

const NEW = ''
const toMib = (q: string | null) => {
  const m = /^(\d+(?:\.\d+)?)(Ki|Mi|Gi|Ti|K|M|G|T)?$/.exec(q ?? '')
  if (!m) return ''
  const unit = m[2] ?? ''
  const base = unit.endsWith('i') ? 1024 : 1000
  const power = unit ? 'KMGT'.indexOf(unit[0]) + 1 : 0
  return String(Math.round((Number(m[1]) * base ** power) / 1024 ** 2))
}

/** Disks, network interfaces, CPU, memory and instance type of one KubeVirt VM. */
export default function KubevirtHardware({ namespace, name, context }: Props) {
  const toast = useToastContext()
  const [hw, setHw] = useState<KubevirtHardwareInfo | null>(null)
  const [busy, setBusy] = useState(false)
  const [ask, setAsk] = useState<{ title: string; message: string; change: KubevirtHardwareChange } | null>(null)
  const [claim, setClaim] = useState(NEW)
  const [diskName, setDiskName] = useState('')
  const [size, setSize] = useState('10')
  const [storageClass, setStorageClass] = useState('')
  const [nicName, setNicName] = useState('')
  const [network, setNetwork] = useState('')
  const [sockets, setSockets] = useState('')
  const [memory, setMemory] = useState('')
  const [type, setType] = useState('')
  const [preference, setPreference] = useState('')

  const load = useCallback(async () => {
    try {
      const next = await getKubevirtHardware(namespace, name, context)
      setHw(next)
      setSockets(String(next.sockets))
      setMemory(toMib(next.memory))
      setType(next.instancetype ?? '')
      setPreference(next.preference ?? '')
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    }
  }, [namespace, name, context, toast])

  useEffect(() => { void load() }, [load])

  if (!hw) return <section><h3 className="font-semibold">Hardware</h3><p className="clean-dim">Loading…</p></section>

  const run = async (change: KubevirtHardwareChange) => {
    setBusy(true)
    try {
      await postKubevirtHardware(namespace, name, change, context)
      toast.success(`Change requested for ${name}`)
      setDiskName('')
      setNicName('')
      await load()
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    } finally {
      setBusy(false)
    }
  }

  const kindOf = (list: KubevirtChoice[], value: string) => list.find((c) => c.name === value)?.kind
  const options = (list: KubevirtChoice[]) => [<option key="" value="">None</option>, ...list.map((c) => <option key={`${c.kind}/${c.name}`} value={c.name}>{c.name}</option>)]

  const sizeChange: KubevirtHardwareChange = { action: 'set_cpu_memory' }
  if (sockets && Number(sockets) !== hw.sockets) sizeChange.sockets = Number(sockets)
  if (memory && memory !== toMib(hw.memory)) sizeChange.memory_mib = Number(memory)
  const typeChange: KubevirtHardwareChange = { action: 'set_instancetype' }
  if (type !== (hw.instancetype ?? '')) Object.assign(typeChange, { instancetype: type, instancetype_kind: kindOf(hw.instancetypes, type) })
  if (preference !== (hw.preference ?? '')) Object.assign(typeChange, { preference, preference_kind: kindOf(hw.preferences, preference) })
  const changed = (c: KubevirtHardwareChange) => Object.keys(c).length > 1

  return (
    <div className="space-y-5" data-testid="kubevirt-hardware">
      {hw.waiting.map((w) => (
        <p key={w.type} role="status">{w.type === 'RestartRequired' ? 'Restart the VM to apply the last change.' : 'This change needs a live migration. With only one node it takes effect at the next restart.'} <span className="clean-dim">{w.message}</span></p>
      ))}

      <section>
        <h3 className="font-semibold mb-1">Disks</h3>
        <ul>
          {hw.disks.map((d) => (
            <li key={d.name} className="flex items-center justify-between gap-3 py-1">
              <span>{d.name} <span className="clean-dim">{d.source}{d.hotplug && d.phase ? ` · ${d.phase}` : ''}</span></span>
              {d.hotplug && (
                <button type="button" className="clean-more" disabled={busy} onClick={() => setAsk({ title: 'Detach disk', message: `Detach ${d.name}? Unmount it in the guest first. The volume and its data are kept.`, change: { action: 'remove_disk', device: d.name } })}>Detach</button>
              )}
            </li>
          ))}
        </ul>
        <form className="flex flex-wrap gap-2 mt-1" onSubmit={(e) => {
          e.preventDefault()
          void run(claim === NEW
            ? { action: 'add_disk', device: diskName.trim(), size_gib: Number(size), storage_class: storageClass || undefined }
            : { action: 'add_disk', device: diskName.trim() || undefined, claim })
        }}>
          <select className="input-field" aria-label="Disk volume" value={claim} onChange={(e) => setClaim(e.target.value)}>
            <option value={NEW}>New blank disk</option>
            {hw.claims.map((c) => <option key={c} value={c}>{c}</option>)}
          </select>
          <input className="input-field flex-1" aria-label="Disk name" placeholder="Disk name" value={diskName} onChange={(e) => setDiskName(e.target.value)} />
          {claim === NEW && (
            <>
              <input className="input-field w-20" type="number" min={1} aria-label="Size in GiB" value={size} onChange={(e) => setSize(e.target.value)} />
              <select className="input-field" aria-label="Storage class" value={storageClass} onChange={(e) => setStorageClass(e.target.value)}>
                <option value="">Default storage</option>
                {hw.storageClasses.map((c) => <option key={c} value={c}>{c}</option>)}
              </select>
            </>
          )}
          <button type="submit" className="btn-secondary text-xs" disabled={busy || (claim === NEW && (!diskName.trim() || !Number(size)))}>Attach</button>
        </form>
      </section>

      <section>
        <h3 className="font-semibold mb-1">Network interfaces</h3>
        <ul>
          {hw.nics.map((n) => (
            <li key={n.name} className="flex items-center justify-between gap-3 py-1">
              <span>{n.name} <span className="clean-dim">{n.network}{n.removing ? ' · removing' : ''}</span></span>
              {n.removable && (
                <button type="button" className="clean-more" disabled={busy} onClick={() => setAsk({ title: 'Remove interface', message: `Remove ${n.name}? Connections over it drop.`, change: { action: 'remove_nic', device: n.name } })}>Remove</button>
              )}
            </li>
          ))}
        </ul>
        {!hw.nicHotplug ? <p className="clean-dim">Adding interfaces needs Multus, which this cluster does not have.</p>
          : hw.networks.length === 0 ? <p className="clean-dim">Create a NetworkAttachmentDefinition in {namespace} to add an interface.</p> : (
            <form className="flex gap-2 mt-1" onSubmit={(e) => { e.preventDefault(); void run({ action: 'add_nic', device: nicName.trim(), network: network || hw.networks[0] }) }}>
              <select className="input-field" aria-label="Network" value={network} onChange={(e) => setNetwork(e.target.value)}>
                {hw.networks.map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
              <input className="input-field flex-1" aria-label="Interface name" placeholder="Interface name" value={nicName} onChange={(e) => setNicName(e.target.value)} />
              <button type="submit" className="btn-secondary text-xs" disabled={busy || !nicName.trim()}>Add</button>
            </form>
          )}
      </section>

      <section>
        <h3 className="font-semibold mb-1">CPU and memory</h3>
        {hw.instancetype ? <p className="clean-dim">{hw.sockets * hw.cores * hw.threads} vCPU · {hw.memory ?? '—'}, set by the instance type.</p> : (
          <form className="flex flex-wrap items-end gap-2" onSubmit={(e) => {
            e.preventDefault()
            setAsk({ title: 'Change CPU and memory', message: hw.running ? 'KubeVirt applies this live by migrating the VM if it can. Otherwise it applies at the next restart.' : 'Applies when the VM starts.', change: sizeChange })
          }}>
            <label className="flex flex-col">CPU sockets<input className="input-field w-24" type="number" min={1} value={sockets} onChange={(e) => setSockets(e.target.value)} /></label>
            <label className="flex flex-col">Memory (MiB)<input className="input-field w-32" type="number" min={64} value={memory} onChange={(e) => setMemory(e.target.value)} /></label>
            <button type="submit" className="btn-secondary text-xs" disabled={busy || !changed(sizeChange)}>Apply</button>
          </form>
        )}
      </section>

      <form className="flex flex-wrap items-end gap-2" onSubmit={(e) => {
        e.preventDefault()
        setAsk({ title: 'Change instance type', message: 'An instance type replaces the CPU and memory settings of the VM. A running VM may need a restart.', change: typeChange })
      }}>
        <label className="flex flex-col">Instance type<select className="input-field" value={type} onChange={(e) => setType(e.target.value)}>{options(hw.instancetypes)}</select></label>
        <label className="flex flex-col">Preference<select className="input-field" value={preference} onChange={(e) => setPreference(e.target.value)}>{options(hw.preferences)}</select></label>
        <button type="submit" className="btn-secondary text-xs" disabled={busy || !changed(typeChange)}>Apply</button>
      </form>

      <ConfirmDialog open={ask !== null} title={ask?.title ?? ''} message={ask?.message ?? ''} confirmLabel={ask?.title ?? 'OK'} onCancel={() => setAsk(null)} onConfirm={() => { const c = ask?.change; setAsk(null); if (c) void run(c) }} />
    </div>
  )
}
