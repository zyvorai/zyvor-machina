// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useState } from 'react'
import { getVmDeletePreview, type VmDeletePreview } from '../../api/vm'
import { formatBytes } from '../../utils/vm'

type Props = {
  vmName: string
  connection?: string | null
  /** The "also delete disk image files" box. */
  deleteDisks: boolean
  /** Shown when the host cannot say what would be removed. */
  fallbackPaths: string[]
}

/** The files a VM delete touches, from the same code that deletes them. */
export default function DeleteFilesPreview({ vmName, connection, deleteDisks, fallbackPaths }: Props) {
  const [preview, setPreview] = useState<VmDeletePreview | null>(null)
  const [failed, setFailed] = useState(false)

  useEffect(() => {
    let cancelled = false
    setPreview(null)
    setFailed(false)
    getVmDeletePreview(vmName, connection)
      .then((p) => { if (!cancelled) setPreview(p) })
      .catch(() => { if (!cancelled) setFailed(true) })
    return () => { cancelled = true }
  }, [vmName, connection])

  if (!preview) {
    if (!failed) return <p className="mt-2 text-xs text-[var(--text-muted)]">Checking files…</p>
    return deleteDisks && fallbackPaths.length > 0 ? (
      <ul className="mt-2 space-y-0.5 text-xs font-mono break-all">
        {fallbackPaths.map((p) => <li key={p}>{p}</li>)}
      </ul>
    ) : null
  }

  const total = preview.remove.reduce((sum, f) => sum + f.size_bytes, 0)

  if (!deleteDisks) {
    return preview.remove.length > 0 ? (
      <p className="mt-2 text-xs text-[var(--text-muted)]">
        {preview.remove.length} file(s), {formatBytes(total)}, will stay on the host.
      </p>
    ) : null
  }

  return (
    <div className="mt-2 max-h-48 space-y-2 overflow-y-auto text-xs" data-testid="delete-files-preview">
      <div>
        <p className="font-medium text-[var(--text-primary)]">
          Will be removed: {preview.remove.length} file(s), {formatBytes(total)}
        </p>
        <ul className="mt-1 space-y-1">
          {preview.remove.map((f) => (
            <li key={f.path} className="break-all font-mono text-[var(--text-secondary)]">
              {f.path} <span className="text-[var(--text-muted)]">({formatBytes(f.size_bytes)})</span>
              {f.warning ? <span className="block font-sans font-semibold">⚠ {f.warning}</span> : null}
            </li>
          ))}
        </ul>
      </div>
      {preview.keep.length > 0 ? (
        <div>
          <p className="font-medium text-[var(--text-primary)]">Will be kept</p>
          <ul className="mt-1 space-y-1">
            {preview.keep.map((f) => (
              <li key={f.path} className="break-all font-mono text-[var(--text-secondary)]">
                {f.path} <span className="font-sans text-[var(--text-muted)]">— {f.reason}</span>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
    </div>
  )
}
