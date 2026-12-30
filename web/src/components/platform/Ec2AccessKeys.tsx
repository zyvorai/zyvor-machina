// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useEffect, useState } from 'react'
import { Copy } from 'lucide-react'
import ConfirmDialog from '../ConfirmDialog'
import { MacGlassPanel } from './mac/PlatformMacUi'
import {
  createEc2AccessKey,
  listEc2AccessKeys,
  revokeEc2AccessKey,
  type Ec2AccessKey,
  type NewEc2AccessKey,
} from '../../api/ec2Keys'
import { useToastContext } from '../../contexts/ToastContext'
import { formatUserError } from '../../utils/apiError'
import { statusBadgeClasses, statusSurfaceClasses, statusToneClass } from '../../utils/semanticColors'

/** The controller sends UTC without a zone marker. */
function when(value: string | null): string {
  if (!value) return 'never'
  const d = new Date(/^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d/.test(value) ? `${value.replace(' ', 'T')}Z` : value)
  return Number.isNaN(d.getTime()) ? value : d.toLocaleString()
}

export default function Ec2AccessKeys() {
  const toast = useToastContext()
  const [keys, setKeys] = useState<Ec2AccessKey[] | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [description, setDescription] = useState('')
  const [creating, setCreating] = useState(false)
  // Held in memory only, until dismissed or the page is left. Never put it in a toast, log or storage.
  const [created, setCreated] = useState<NewEc2AccessKey | null>(null)
  const [revokeId, setRevokeId] = useState<string | null>(null)

  const load = useCallback(async () => {
    try {
      setKeys(await listEc2AccessKeys())
      setError(null)
    } catch (e) {
      setError(formatUserError(e))
    }
  }, [])

  useEffect(() => { void load() }, [load])

  const copy = async (value: string, what: string) => {
    try { await navigator.clipboard.writeText(value); toast.success(`${what} copied`) }
    catch { toast.error('Copy failed — select the text and copy it manually') }
  }

  const create = async () => {
    if (creating) return
    setCreating(true)
    try {
      setCreated(await createEc2AccessKey(description.trim()))
      setDescription('')
      await load()
    } catch (e) {
      toast.error(formatUserError(e))
    } finally {
      setCreating(false)
    }
  }

  return (
    <div data-testid="ec2-access-keys">
      <MacGlassPanel
        title="EC2 access keys"
        subtitle="Signing keys for AWS tools. Point them at the /ec2 path of the controller (port 5093 by default), not at this console."
      >
        {error && (
          <div className="flex flex-wrap items-center gap-2 mb-3">
            <p role="alert" className={`text-sm ${statusToneClass('error')}`}>{error}</p>
            <button type="button" className="btn-secondary text-xs" onClick={() => void load()}>Try again</button>
          </div>
        )}
        {keys === null ? (
          !error && <p className="text-sm text-[var(--text-muted)]">Loading…</p>
        ) : (
          <div className="space-y-4">
            {created && (
              <div role="group" aria-label="New access key" className={`rounded-xl p-4 text-sm space-y-3 ${statusSurfaceClasses('warn')}`}>
                <p className={statusToneClass('warn')}>Copy the secret access key now — it cannot be shown again.</p>
                {([['Access key ID', created.access_key_id], ['Secret access key', created.secret_access_key]] as const).map(([label, value]) => (
                  <div key={label} className="flex items-start gap-2">
                    <div className="flex-1 min-w-0">
                      <p className="text-xs text-[var(--text-muted)]">{label}</p>
                      <code className="block break-all text-xs text-[var(--text-secondary)]">{value}</code>
                    </div>
                    <button type="button" className="btn-secondary text-xs shrink-0 inline-flex items-center gap-1" aria-label={`Copy ${label.toLowerCase()}`} onClick={() => void copy(value, label)}>
                      <Copy className="w-3.5 h-3.5" /> Copy
                    </button>
                  </div>
                ))}
                <button type="button" className="btn-secondary text-xs" onClick={() => setCreated(null)}>I have saved it</button>
              </div>
            )}

            <form className="flex flex-wrap items-end gap-3" onSubmit={(e) => { e.preventDefault(); void create() }}>
              <label className="block space-y-1 flex-1 min-w-[12rem]">
                <span className="text-xs text-[var(--text-muted)]">Description (optional)</span>
                <input className="input w-full" maxLength={200} placeholder="terraform on build server" value={description} onChange={(e) => setDescription(e.target.value)} />
              </label>
              <button type="submit" className="btn-primary text-sm disabled:opacity-40" disabled={creating}>
                {creating ? 'Creating…' : 'Create access key'}
              </button>
            </form>
            <p className="text-xs text-[var(--text-muted)]">
              A key acts with the account and role listed beside it. Through this console that can be the platform service account rather than your own sign-in.
            </p>

            {keys.length === 0 ? (
              <p className="text-sm text-[var(--text-muted)]">No EC2 access keys yet.</p>
            ) : (
              <ul className="divide-y divide-[var(--apple-hairline)]" aria-label="EC2 access keys">
                {keys.map((k) => (
                  <li key={k.access_key_id} className="flex flex-wrap items-center gap-x-3 gap-y-1 py-3">
                    <div className="flex-1 min-w-[12rem]">
                      <p className="flex flex-wrap items-center gap-2">
                        <code className="text-xs break-all text-[var(--text-primary)]">{k.access_key_id}</code>
                        {k.revoked && <span className={`text-[10px] uppercase px-1.5 py-0.5 rounded ${statusBadgeClasses('error')}`}>Revoked</span>}
                      </p>
                      {k.description && <p className="text-sm text-[var(--text-secondary)] break-words">{k.description}</p>}
                      <p className="text-xs text-[var(--text-muted)]">
                        {k.username} ({k.role}) · created {when(k.created_at)} · last used {when(k.last_used_at)}
                      </p>
                    </div>
                    {!k.revoked && (
                      <button type="button" className="btn-secondary text-xs" aria-label={`Revoke ${k.access_key_id}`} onClick={() => setRevokeId(k.access_key_id)}>
                        Revoke
                      </button>
                    )}
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}
      </MacGlassPanel>
      <ConfirmDialog
        open={revokeId !== null}
        title="Revoke access key"
        message={`Revoke ${revokeId}? Anything signing requests with it stops working immediately. This cannot be undone.`}
        confirmLabel="Revoke"
        variant="danger"
        onCancel={() => setRevokeId(null)}
        onConfirm={async () => {
          const id = revokeId
          setRevokeId(null)
          if (!id) return
          try {
            await revokeEc2AccessKey(id)
            if (created?.access_key_id === id) setCreated(null)
            toast.success('Access key revoked')
            await load()
          } catch (e) {
            toast.error(formatUserError(e))
          }
        }}
      />
    </div>
  )
}
