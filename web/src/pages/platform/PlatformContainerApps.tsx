// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useState } from 'react'
import { Link } from 'react-router'
import { Container, Plus, Trash2 } from 'lucide-react'
import { applyApp, deleteApp, listApps, type ContainerApp } from '../../api/apps'
import ConfirmDialog from '../../components/ConfirmDialog'
import GlassDataTable from '../../components/platform/GlassDataTable'
import PlatformPageChrome, { PlatformRefreshButton } from '../../components/platform/PlatformPageChrome'
import { MacGlassPanel } from '../../components/platform/mac/PlatformMacUi'
import {
  CopyCount,
  ExperimentalNotice,
  deleteMessage,
  placementSummary,
  usePolled,
} from '../../components/platform/ContainerAppParts'
import { useToastContext } from '../../contexts/ToastContext'
import { formatUserError } from '../../utils/apiError'
import { hubLinkClasses, statusSurfaceClasses, statusToneClass } from '../../utils/semanticColors'

const EXAMPLE = `app: web
project: default
image: docker.io/library/nginx:alpine
replicas: 2
resources: { cpu: 0.5, memory: 256Mi }
`

export default function PlatformContainerApps() {
  const toast = useToastContext()
  const { data, error, loading, reload } = usePolled(listApps)
  const [showApply, setShowApply] = useState(false)
  const [spec, setSpec] = useState(EXAMPLE)
  const [applying, setApplying] = useState(false)
  const [applyError, setApplyError] = useState<string | null>(null)
  const [deleteTarget, setDeleteTarget] = useState<ContainerApp | null>(null)
  const apps = data ?? []

  const onApply = async (e: React.FormEvent) => {
    e.preventDefault()
    if (applying || !spec.trim()) return
    setApplying(true)
    setApplyError(null)
    try {
      const res = await applyApp(spec)
      toast.success(`Applied ${res.project}/${res.name}: ${res.replicas} wanted`)
      setShowApply(false)
      await reload()
    } catch (err: unknown) {
      setApplyError(formatUserError(err))
    } finally {
      setApplying(false)
    }
  }

  const onDelete = async (app: ContainerApp) => {
    try {
      await deleteApp(app.project, app.name)
      toast.success(`Deleted ${app.project}/${app.name}`)
      await reload()
    } catch (err: unknown) {
      toast.error(formatUserError(err))
    }
  }

  return (
    <PlatformPageChrome
      eyebrow="Platform"
      title="Container Apps"
      className="apple-page--hero hub-page"
      subtitle="Containers kept running across your hosts. Experimental."
      icon={<Container className="w-6 h-6 text-[var(--text-muted)]" />}
      loading={loading}
      error={error}
      errorTitle={data ? 'Could not refresh; showing the last answer' : 'Apps unavailable'}
      onErrorRetry={() => void reload()}
      actions={
        <div className="flex items-center gap-2">
          <button type="button" className="btn-primary text-sm" onClick={() => setShowApply((v) => !v)} aria-expanded={showApply}>
            <Plus className="w-4 h-4" /> Apply app file
          </button>
          <PlatformRefreshButton onClick={() => void reload()} />
        </div>
      }
      contentClassName="space-y-4"
    >
      <ExperimentalNotice />

      {showApply && (
        <MacGlassPanel
          title="Apply app file"
          subtitle="YAML or JSON. Creates the app, or replaces the one with the same project and name."
        >
          <form className="space-y-3" onSubmit={onApply}>
            <textarea
              aria-label="App file"
              className="input w-full font-mono text-xs"
              rows={10}
              spellCheck={false}
              value={spec}
              onChange={(e) => setSpec(e.target.value)}
            />
            <p className="text-xs text-[var(--text-muted)]">
              Send the whole file each time: settings you leave out, including env, command and ports, are not kept
              from before. Environment values are stored unencrypted, so do not put secrets in them. Applying needs
              the operator role.
            </p>
            {applyError && (
              <p role="alert" className={`rounded-lg p-3 text-sm ${statusSurfaceClasses('error')} ${statusToneClass('error')}`}>
                {applyError}
              </p>
            )}
            <div className="flex gap-2">
              <button type="submit" className="btn-primary text-sm disabled:opacity-40" disabled={applying || !spec.trim()}>
                {applying ? 'Applying…' : 'Apply'}
              </button>
              <button type="button" className="btn-secondary text-sm" onClick={() => setShowApply(false)}>Cancel</button>
            </div>
          </form>
        </MacGlassPanel>
      )}

      {/* Nothing is known until a list has arrived, so a failed first load shows no empty state. */}
      {data && (
        <GlassDataTable
          title="Apps"
          columns={
            <>
              <th scope="col" className="p-3 text-left">App</th>
              <th scope="col" className="p-3 text-left">Project</th>
              <th scope="col" className="p-3 text-left">Image</th>
              <th scope="col" className="p-3 text-left">Copies</th>
              <th scope="col" className="p-3 text-left">Placement</th>
              <th scope="col" className="p-3 text-right"><span className="sr-only">Actions</span></th>
            </>
          }
          isEmpty={apps.length === 0}
          empty={{
            icon: Container,
            title: 'No apps to show',
            subtitle: 'Apply an app file to run one. Apps in projects you are not a member of are not listed.',
          }}
        >
          {apps.map((app) => (
            <tr key={`${app.project}/${app.name}`} className="border-b border-white/[0.04] align-top">
              <td className="p-3">
                <Link
                  to={`/platform/apps/${encodeURIComponent(app.project)}/${encodeURIComponent(app.name)}`}
                  className={hubLinkClasses()}
                >
                  {app.name}
                </Link>
              </td>
              <td className="p-3 text-[var(--text-muted)]">{app.project}</td>
              <td className="p-3 font-mono text-xs break-all">{app.image}</td>
              <td className="p-3 whitespace-nowrap"><CopyCount app={app} /></td>
              <td className="p-3 text-[var(--text-muted)]">
                {placementSummary(app) || 'Not placed'}
                {app.status && <div className={`text-xs ${statusToneClass('warn')}`}>{app.status}</div>}
              </td>
              <td className="p-3 text-right">
                <button
                  type="button"
                  className="btn-secondary text-xs"
                  aria-label={`Delete ${app.project}/${app.name}`}
                  onClick={() => setDeleteTarget(app)}
                >
                  <Trash2 className="w-3 h-3 inline" />
                </button>
              </td>
            </tr>
          ))}
        </GlassDataTable>
      )}

      <ConfirmDialog
        open={deleteTarget !== null}
        title="Delete app"
        message={deleteTarget ? deleteMessage(deleteTarget) : ''}
        confirmLabel="Delete"
        variant="danger"
        onCancel={() => setDeleteTarget(null)}
        onConfirm={() => {
          const target = deleteTarget
          setDeleteTarget(null)
          if (target) void onDelete(target)
        }}
      />
    </PlatformPageChrome>
  )
}
