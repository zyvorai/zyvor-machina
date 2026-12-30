// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useRef, useState } from 'react'
import { Link } from 'react-router'
import { Container, Plus, Trash2 } from 'lucide-react'
import {
  appTarget,
  applyApp,
  deleteApp,
  getApp,
  isUnaddressableProject,
  listApps,
  type ContainerApp,
} from '../../api/apps'
import ConfirmDialog from '../../components/ConfirmDialog'
import GlassDataTable from '../../components/platform/GlassDataTable'
import PlatformPageChrome, { PlatformRefreshButton } from '../../components/platform/PlatformPageChrome'
import { MacGlassPanel } from '../../components/platform/mac/PlatformMacUi'
import {
  CopyCount,
  ExperimentalNotice,
  appCell,
  appRow,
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

const appKey = (app: { project: string; name: string }) => `${app.project}/${app.name}`

const replaceMessage = (app: ContainerApp) =>
  `App "${app.name}" already exists in project "${app.project}" (image ${app.image}, ${app.replicas} wanted). `
  + 'Applying replaces it with this file. Settings the file leaves out, including env, command and ports, are not kept.'

/** Whether the controller said there is no such app, as opposed to failing to say. */
const isMissingApp = (e: unknown) => (e as { error_code?: string } | null)?.error_code === 'not_found'

export default function PlatformContainerApps() {
  const toast = useToastContext()
  const { data, error, loading, reload } = usePolled(listApps)
  const [showApply, setShowApply] = useState(false)
  const [spec, setSpec] = useState(EXAMPLE)
  const [applying, setApplying] = useState(false)
  const [applyError, setApplyError] = useState<string | null>(null)
  const [deleteTarget, setDeleteTarget] = useState<ContainerApp | null>(null)
  const [replace, setReplace] = useState<{ spec: string; app: ContainerApp } | null>(null)
  const [deleting, setDeleting] = useState<ReadonlySet<string>>(new Set())
  const apps = data ?? []
  // Refs, because both are read after an await.
  const busy = useRef(false)
  const form = useRef({ open: false, visit: 0 })

  const openForm = (open: boolean) => {
    form.current = { open, visit: form.current.visit + (open ? 0 : 1) }
    setShowApply(open)
    if (!open) setApplyError(null)
  }

  /** Runs one step of applying at a time, and reports its failure even if the form has been closed. */
  const applyStep = async (step: () => Promise<void>) => {
    if (busy.current) return
    busy.current = true
    setApplying(true)
    setApplyError(null)
    try {
      await step()
    } catch (err: unknown) {
      if (form.current.open) setApplyError(formatUserError(err))
      else toast.error(formatUserError(err))
    } finally {
      busy.current = false
      setApplying(false)
    }
  }

  const send = async (file: string) => {
    const res = await applyApp(file)
    toast.success(`Applied ${res.project}/${res.name}: ${res.replicas} wanted`)
    openForm(false)
    await reload()
  }

  const onApply = (e: React.FormEvent) => {
    e.preventDefault()
    if (!spec.trim()) return
    const { visit } = form.current
    void applyStep(async () => {
      const target = appTarget(spec)
      if (target && isUnaddressableProject(target.project)) {
        throw new Error('A project cannot be called "." or "..": its apps could not be opened or deleted')
      }
      // Asked afresh: the list can be 10 s old, or may never have loaded.
      const existing = target && await getApp(target.project, target.name).catch((err: unknown) => {
        if (isMissingApp(err)) return null
        throw err
      })
      // Cancelled while we were asking.
      if (visit !== form.current.visit) return
      if (existing) setReplace({ spec, app: existing })
      else await send(spec)
    })
  }

  const onDelete = async (app: ContainerApp) => {
    const key = appKey(app)
    setDeleting((keys) => new Set(keys).add(key))
    try {
      await deleteApp(app.project, app.name)
      toast.success(`Deleted ${key}`)
      await reload()
    } catch (err: unknown) {
      toast.error(formatUserError(err))
    } finally {
      setDeleting((keys) => new Set([...keys].filter((k) => k !== key)))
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
          <button type="button" className="btn-primary text-sm" onClick={() => openForm(!showApply)} aria-expanded={showApply}>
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
              <p role="alert" className={`rounded-lg p-3 text-sm [overflow-wrap:anywhere] ${statusSurfaceClasses('error')} ${statusToneClass('error')}`}>
                {applyError}
              </p>
            )}
            <div className="flex gap-2">
              <button type="submit" className="btn-primary text-sm disabled:opacity-40" disabled={applying || !spec.trim()}>
                {applying ? 'Applying…' : 'Apply'}
              </button>
              <button type="button" className="btn-secondary text-sm" onClick={() => openForm(false)}>Cancel</button>
            </div>
          </form>
        </MacGlassPanel>
      )}

      {/* Nothing is known until a list has arrived, so a failed first load shows no empty state. */}
      {data && (
        <GlassDataTable
          title="Apps"
          stackOnPhone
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
          {apps.map((app) => {
            const key = appKey(app)
            const unaddressable = isUnaddressableProject(app.project)
            const pending = deleting.has(key)
            return (
              <tr key={key} className={appRow}>
                <td className={appCell} data-label="App">
                  <div className="min-w-24 [overflow-wrap:anywhere]">
                    {unaddressable ? app.name : (
                      <Link
                        to={`/platform/apps/${encodeURIComponent(app.project)}/${encodeURIComponent(app.name)}`}
                        className={hubLinkClasses()}
                      >
                        {app.name}
                      </Link>
                    )}
                  </div>
                </td>
                <td className={`${appCell} text-[var(--text-muted)]`} data-label="Project">
                  <div className="min-w-24 [overflow-wrap:anywhere]">{app.project}</div>
                </td>
                <td className={`${appCell} font-mono text-xs`} data-label="Image">
                  <div className="sm:min-w-64 [overflow-wrap:anywhere]">{app.image}</div>
                </td>
                <td className={`${appCell} sm:whitespace-nowrap`} data-label="Copies"><CopyCount app={app} /></td>
                <td className={`${appCell} text-[var(--text-muted)]`} data-label="Placement">
                  <div className="sm:min-w-56 [overflow-wrap:anywhere]">
                    {placementSummary(app) || 'Not placed'}
                    {app.status && <div className={`text-xs ${statusToneClass('warn')}`}>{app.status}</div>}
                  </div>
                </td>
                <td className={`${appCell} text-right`}>
                  <button
                    type="button"
                    className="btn-secondary text-xs disabled:opacity-40"
                    aria-label={`Delete ${key}`}
                    disabled={pending || unaddressable}
                    onClick={() => setDeleteTarget(app)}
                  >
                    <Trash2 className="w-3 h-3 inline" />
                    <span className={pending ? 'ml-1' : 'ml-1 sm:hidden'}>{pending ? 'Deleting…' : 'Delete'}</span>
                  </button>
                  {unaddressable && (
                    <p className="mt-1 text-xs text-[var(--text-muted)] sm:ml-auto sm:w-40">
                      A project called "{app.project}" cannot be opened or deleted here.
                    </p>
                  )}
                </td>
              </tr>
            )
          })}
        </GlassDataTable>
      )}

      <ConfirmDialog
        open={replace !== null}
        title="Replace app"
        message={replace ? replaceMessage(replace.app) : ''}
        confirmLabel="Replace"
        variant="warning"
        onCancel={() => setReplace(null)}
        onConfirm={() => {
          const file = replace?.spec
          setReplace(null)
          if (file) void applyStep(() => send(file))
        }}
      />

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
