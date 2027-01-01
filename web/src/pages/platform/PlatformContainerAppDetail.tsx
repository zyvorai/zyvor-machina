// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useState } from 'react'
import { useNavigate, useParams } from 'react-router'
import { Container, Trash2 } from 'lucide-react'
import { deleteApp, getApp } from '../../api/apps'
import ConfirmDialog from '../../components/ConfirmDialog'
import GlassDataTable from '../../components/platform/GlassDataTable'
import PlatformPageChrome, { PlatformBackLink, PlatformRefreshButton } from '../../components/platform/PlatformPageChrome'
import { MacGlassPanel } from '../../components/platform/mac/PlatformMacUi'
import {
  CopyCount,
  ExperimentalNotice,
  appCell,
  appRow,
  copyTone,
  deleteMessage,
  usePolled,
} from '../../components/platform/ContainerAppParts'
import { useToastContext } from '../../contexts/ToastContext'
import { formatUserError } from '../../utils/apiError'
import { statusBadgeClasses, statusToneClass } from '../../utils/semanticColors'

export default function PlatformContainerAppDetail() {
  const { project = '', name = '' } = useParams()
  const navigate = useNavigate()
  const toast = useToastContext()
  const fetcher = useCallback(() => getApp(project, name), [project, name])
  const { data: app, error, loading, reload } = usePolled(fetcher)
  const [confirmDelete, setConfirmDelete] = useState(false)
  const [deleting, setDeleting] = useState(false)

  const onDelete = async () => {
    setConfirmDelete(false)
    setDeleting(true)
    try {
      await deleteApp(project, name)
      toast.success(`Deleted ${project}/${name}`)
      navigate('/platform/apps')
    } catch (e: unknown) {
      toast.error(formatUserError(e))
      setDeleting(false)
    }
  }

  return (
    <PlatformPageChrome
      eyebrow="Container app"
      title={name}
      className="apple-page--hero hub-page"
      subtitle={<span className="[overflow-wrap:anywhere]">Project {project}. Experimental.</span>}
      icon={<Container className="w-6 h-6 text-[var(--text-muted)]" />}
      prepend={<PlatformBackLink to="/platform/apps" label="Container Apps" />}
      loading={loading}
      error={error}
      errorTitle={app ? 'Could not refresh; showing the last answer' : 'App unavailable'}
      onErrorRetry={() => void reload()}
      actions={
        <div className="flex items-center gap-2">
          {app && (
            <button type="button" className="btn-destructive text-sm disabled:opacity-40" disabled={deleting} onClick={() => setConfirmDelete(true)}>
              <Trash2 className="w-4 h-4" /> {deleting ? 'Deleting…' : 'Delete'}
            </button>
          )}
          <PlatformRefreshButton onClick={() => void reload()} />
        </div>
      }
      contentClassName="space-y-4"
    >
      <ExperimentalNotice />
      {app && (
        <>
          <MacGlassPanel title="Wanted and running" subtitle="Environment values, command and ports are not returned by the API.">
            <dl className="grid gap-3 sm:grid-cols-3 text-sm">
              <div>
                <dt className="text-xs text-[var(--text-muted)]">Copies</dt>
                <dd><CopyCount app={app} /></dd>
              </div>
              <div>
                <dt className="text-xs text-[var(--text-muted)]">Image</dt>
                <dd className="font-mono text-xs break-all">{app.image}</dd>
              </div>
              <div>
                <dt className="text-xs text-[var(--text-muted)]">Version</dt>
                <dd>{app.generation}</dd>
              </div>
            </dl>
            {app.status && <p role="status" className={`mt-3 text-sm [overflow-wrap:anywhere] ${statusToneClass('warn')}`}>{app.status}</p>}
          </MacGlassPanel>

          <GlassDataTable
            title="Copies"
            stackOnPhone
            columns={
              <>
                <th scope="col" className="p-3 text-left">Host</th>
                <th scope="col" className="p-3 text-left">State</th>
                <th scope="col" className="p-3 text-left">Image</th>
                <th scope="col" className="p-3 text-left">Start attempts</th>
                <th scope="col" className="p-3 text-left">Last error</th>
              </>
            }
            isEmpty={app.copies.length === 0}
            empty={{
              icon: Container,
              title: 'No copies placed',
              subtitle: app.replicas === 0 ? 'This app asks for zero copies.' : 'The controller has not placed a copy yet.',
            }}
          >
            {app.copies.map((c) => (
              <tr key={c.id} className={appRow}>
                <td className={appCell} data-label="Host">
                  <div className="min-w-32 [overflow-wrap:anywhere]">{c.host || 'unknown host'}</div>
                </td>
                <td className={appCell} data-label="State">
                  <div className="min-w-24 max-w-48 [overflow-wrap:anywhere]">
                    <span className={`px-2 py-0.5 rounded-full text-xs ${statusBadgeClasses(copyTone(c.state))}`}>{c.state}</span>
                  </div>
                </td>
                <td className={`${appCell} font-mono text-xs`} data-label="Image">
                  <div className="sm:min-w-64 [overflow-wrap:anywhere]">{c.image}</div>
                </td>
                <td className={`${appCell} tabular-nums`} data-label="Start attempts">{c.attempts}</td>
                <td className={`${appCell} text-xs text-[var(--text-muted)]`} data-label="Last error">
                  <div className="sm:min-w-48 [overflow-wrap:anywhere]">{c.error || '—'}</div>
                </td>
              </tr>
            ))}
          </GlassDataTable>
        </>
      )}

      <ConfirmDialog
        open={confirmDelete}
        title="Delete app"
        message={deleteMessage({ project, name })}
        confirmLabel="Delete"
        variant="danger"
        onCancel={() => setConfirmDelete(false)}
        onConfirm={() => void onDelete()}
      />
    </PlatformPageChrome>
  )
}
