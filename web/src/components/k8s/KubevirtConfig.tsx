// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useEffect, useState } from 'react'
import ConfirmDialog from '../ConfirmDialog'
import {
  createKubevirtPool, deleteKubevirtPool, getKubevirtConfig, getKubevirtPools, scaleKubevirtPool,
  setKubevirtConfig, setKubevirtCredentials, type KubevirtConfig as Config, type KubevirtPool,
} from '../../api/kubevirtConfig'
import { useToastContext } from '../../contexts/ToastContext'
import { formatUserError } from '../../utils/apiError'

type Props = { namespace: string; name: string; context?: string }

/** "key=value" lines to a selector map; a line without "=" means an empty value. */
export const parseSelector = (text: string): Record<string, string> =>
  Object.fromEntries(
    text.split(/[\n,]/).map((l) => l.trim()).filter(Boolean).map((l) => {
      const at = l.indexOf('=')
      return at < 0 ? [l, ''] : [l.slice(0, at).trim(), l.slice(at + 1).trim()]
    }),
  )

const showSelector = (s: Record<string, string>) => Object.entries(s).map(([k, v]) => `${k}=${v}`).join('\n')

/** Network, guest access, run and placement settings, and pools for one KubeVirt VM. */
export default function KubevirtConfig({ namespace, name, context }: Props) {
  const toast = useToastContext()
  const [config, setConfig] = useState<Config | null>(null)
  const [pools, setPools] = useState<KubevirtPool[] | null>(null)
  const [poolError, setPoolError] = useState('')
  const [busy, setBusy] = useState(false)
  const [remove, setRemove] = useState<string | null>(null)

  const [method, setMethod] = useState<'agent' | 'cloudinit'>('agent')
  const [user, setUser] = useState('')
  const [password, setPassword] = useState('')
  const [keys, setKeys] = useState('')

  const [run, setRun] = useState('')
  const [eviction, setEviction] = useState('')
  const [selector, setSelector] = useState('')

  const [poolName, setPoolName] = useState('')
  const [replicas, setReplicas] = useState(2)

  const load = useCallback(async () => {
    try {
      const c = await getKubevirtConfig(namespace, name, context)
      setConfig(c)
      setRun(c.runStrategy)
      setEviction(c.evictionStrategy ?? '')
      setSelector(showSelector(c.nodeSelector))
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    }
  }, [namespace, name, context, toast])

  const loadPools = useCallback(async () => {
    try {
      setPools(await getKubevirtPools(namespace, context))
      setPoolError('')
    } catch (e: unknown) {
      setPoolError(formatUserError(e))
    }
  }, [namespace, context])

  useEffect(() => { void load(); void loadPools() }, [load, loadPools])

  const act = async (what: () => Promise<unknown>, done: string, after: () => Promise<void> = load) => {
    setBusy(true)
    try {
      await what()
      toast.success(done)
      await after()
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    } finally {
      setBusy(false)
    }
  }

  const saveAccess = () => {
    const sshKeys = keys.split('\n').map((k) => k.trim()).filter(Boolean)
    void act(async () => {
      await setKubevirtCredentials(namespace, name, { method, user: user.trim(), password: password || undefined, sshKeys }, context)
      setPassword('')
    }, 'Access saved')
  }

  const saveSettings = () => {
    if (!config) return
    const body: { runStrategy?: string; evictionStrategy?: string; nodeSelector?: Record<string, string> } = {}
    if (run !== config.runStrategy) body.runStrategy = run
    if (eviction !== (config.evictionStrategy ?? '')) body.evictionStrategy = eviction
    if (selector !== showSelector(config.nodeSelector)) body.nodeSelector = parseSelector(selector)
    if (Object.keys(body).length === 0) return
    void act(() => setKubevirtConfig(namespace, name, body, context), 'Settings saved')
  }

  if (!config) return null

  return (
    <div className="space-y-5" data-testid="kubevirt-config">
      {config.restartRequired && <p role="status">Restart the VM to apply its new settings.</p>}

      <section>
        <h3 className="font-semibold mb-1">Network</h3>
        {config.interfaces.length === 0 ? <p className="clean-dim">The VM is not running.</p> : (
          <ul>
            {config.interfaces.map((i, n) => (
              <li key={`${i.name ?? i.network}-${n}`} className="flex justify-between gap-3">
                <span>{i.name ?? i.network ?? '—'} <span className="clean-dim">{i.mac}</span></span>
                <span className="clean-dim text-right break-all">{i.ips.join(', ') || 'no address'}</span>
              </li>
            ))}
          </ul>
        )}
      </section>

      <details>
        <summary className="font-semibold cursor-pointer">Guest access</summary>
        <form className="space-y-2 mt-2" onSubmit={(e) => { e.preventDefault(); saveAccess() }}>
          <select className="input-field w-full" aria-label="Method" value={method} onChange={(e) => setMethod(e.target.value as 'agent' | 'cloudinit')}>
            <option value="agent">Guest agent (running VM)</option>
            <option value="cloudinit" disabled={!config.cloudInit}>Cloud-init (first boot)</option>
          </select>
          <input className="input-field w-full" aria-label="User name" placeholder="User name" autoComplete="off" value={user} onChange={(e) => setUser(e.target.value)} />
          <input className="input-field w-full" aria-label="Password" type="password" placeholder="New password (optional)" autoComplete="new-password" value={password} onChange={(e) => setPassword(e.target.value)} />
          <textarea className="input-field w-full" aria-label="SSH public keys" rows={2} placeholder="SSH public keys, one per line (optional)" value={keys} onChange={(e) => setKeys(e.target.value)} />
          <p className="clean-dim">
            {method === 'agent'
              ? 'The user must exist in the guest. The keys replace that user’s authorized keys. Fedora and RHEL also need: setsebool -P virt_qemu_ga_manage_ssh on.'
              : 'Applied when the guest first boots.'}
          </p>
          <button type="submit" className="btn-secondary text-xs" disabled={busy || !user.trim() || (!password && !keys.trim())}>Save access</button>
        </form>
      </details>

      <details>
        <summary className="font-semibold cursor-pointer">Run and placement</summary>
        <form className="space-y-2 mt-2" onSubmit={(e) => { e.preventDefault(); saveSettings() }}>
          <label className="block">Run strategy
            <select className="input-field w-full" value={run} onChange={(e) => setRun(e.target.value)}>
              {['Always', 'RerunOnFailure', 'Manual', 'Halted'].map((s) => <option key={s} value={s}>{s}</option>)}
              {!['Always', 'RerunOnFailure', 'Manual', 'Halted'].includes(config.runStrategy) && <option value={config.runStrategy}>{config.runStrategy}</option>}
            </select>
          </label>
          <label className="block">When the node is drained
            <select className="input-field w-full" value={eviction} onChange={(e) => setEviction(e.target.value)}>
              <option value="">Cluster default</option>
              <option value="None">Shut down</option>
              <option value="LiveMigrate">Live migrate</option>
              <option value="LiveMigrateIfPossible">Live migrate if possible</option>
              <option value="External">External controller</option>
            </select>
          </label>
          <label className="block">Node selector
            <textarea className="input-field w-full" rows={2} placeholder="key=value, one per line" value={selector} onChange={(e) => setSelector(e.target.value)} />
          </label>
          <p className="clean-dim">
            {config.node ? `Running on ${config.node}.` : 'Not running.'}
            {config.nodes.length > 0 && ' Nodes:'}
          </p>
          <div className="flex flex-wrap gap-2">
            {config.nodes.map((n) => (
              <button key={n} type="button" className="clean-more" onClick={() => setSelector(`kubernetes.io/hostname=${n}`)}>{n}</button>
            ))}
          </div>
          <button type="submit" className="btn-secondary text-xs" disabled={busy}>Save settings</button>
        </form>
      </details>

      <details>
        <summary className="font-semibold cursor-pointer">Pools</summary>
        <div className="space-y-2 mt-2">
          {poolError ? <p className="clean-dim">{poolError}</p> : pools?.length === 0 ? <p className="clean-dim">No pools in {namespace}.</p> : (
            <ul>
              {pools?.map((p) => (
                <li key={p.name} className="flex items-center justify-between gap-3 py-1">
                  <span>{p.name} <span className="clean-dim">{p.ready} of {p.replicas} ready</span></span>
                  <span className="flex items-center gap-2">
                    <button type="button" className="clean-more" aria-label={`Remove one VM from ${p.name}`} disabled={busy || p.replicas === 0} onClick={() => void act(() => scaleKubevirtPool(namespace, p.name, p.replicas - 1, context), 'Scaling', loadPools)}>−</button>
                    <button type="button" className="clean-more" aria-label={`Add one VM to ${p.name}`} disabled={busy} onClick={() => void act(() => scaleKubevirtPool(namespace, p.name, p.replicas + 1, context), 'Scaling', loadPools)}>+</button>
                    <button type="button" className="clean-more" disabled={busy} onClick={() => setRemove(p.name)}>Delete</button>
                  </span>
                </li>
              ))}
            </ul>
          )}
          <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); void act(() => createKubevirtPool(namespace, poolName.trim(), name, replicas, context), 'Pool created', loadPools) }}>
            <input className="input-field flex-1" aria-label="Pool name" placeholder="Pool name" value={poolName} onChange={(e) => setPoolName(e.target.value)} />
            <input className="input-field w-20" aria-label="Number of VMs" type="number" min={0} max={50} value={replicas} onChange={(e) => setReplicas(Number(e.target.value))} />
            <button type="submit" className="btn-secondary text-xs" disabled={busy || !poolName.trim()}>Create from this VM</button>
          </form>
        </div>
      </details>

      <ConfirmDialog open={remove !== null} title="Delete pool" message={`Delete ${remove ?? ''} and all of its VMs? This cannot be undone.`} confirmLabel="Delete pool" onCancel={() => setRemove(null)}
        onConfirm={() => { const p = remove; setRemove(null); if (p) void act(() => deleteKubevirtPool(namespace, p, context), 'Pool deleted', loadPools) }} />
    </div>
  )
}
