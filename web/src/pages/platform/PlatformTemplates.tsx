// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { cloudUserProblem, pluginPublishProblem, templatePublishProblem, vmNameProblem } from '../../utils/templateForms'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { Link } from 'react-router'
import { GitBranch, Loader2, Package, Plus, Star, Upload } from 'lucide-react'
import { readSshPubkeyFile } from '../../utils/sshPubkeyImport'
import DetailTabs from '../../components/platform/DetailTabs'
import PlatformPageChrome, { PlatformBackLink, PlatformRefreshButton, platformStatSubtitle } from '../../components/platform/PlatformPageChrome'
import OverflowMenu from '../../components/clean/OverflowMenu'
import { TahoeListEmpty, TahoeTableWrap, TahoeToolbar } from '../../components/platform/tahoe/TahoeListKit'
import { usePlatformTabState } from '../../hooks/usePlatformTabState'
import type { TemplateReadiness } from '../../api/platform'
import { MacSheet } from '../../components/platform/mac/PlatformMacUi'
import {
  createFromTemplate,
  createTemplate,
  deleteTemplate,
  getTemplateReadiness,
  getMarketplacePlugins,
  installMarketplacePlugin,
  publishMarketplacePlugin,
  listMarketplaceTemplates,
  listPlatformTemplates,
  listMissingTemplateImages,
  seedDefaultTemplates,
  uninstallMarketplacePlugin,
  type MarketplacePlugin,
  type PlatformTemplate,
} from '../../api/platform'
import TemplateMissingImagesPanel from '../../components/platform/TemplateMissingImagesPanel'
import ImageSharing from '../../components/platform/ImageSharing'
import { listImageShares } from '../../api/nativeTemplates'
import VmWizardReadinessBanner from '../../components/platform/VmWizardReadinessBanner'
import { approvePlatformTemplate, syncGitTemplates, syncGitTemplatesWebhook } from '../../api/platformTemplatesExtra'
import { cloudInitUserForOs } from '../../components/platform/vmWizardCatalog'
import { useToastContext } from '../../contexts/ToastContext'
import { usePlatformDesktopTier } from '../../hooks/usePlatformDesktopTier'
import { formatUserError } from '../../utils/apiError'
import { toastQueuedOperation } from '../../utils/platformTaskToast'
import { statusBadgeClasses, statusToneClass, hubLinkClasses } from '../../utils/semanticColors'

const CATEGORIES = ['All', 'Linux', 'Windows', 'Database', 'Appliance'] as const
const PLUGIN_CATEGORIES = ['All', 'automation', 'observability', 'migration', 'security', 'kubernetes', 'networking'] as const

type TabId = 'templates' | 'plugins'

const MARKETPLACE_TABS = [
  { id: 'templates' as const, label: 'Templates' },
  { id: 'plugins' as const, label: 'Plugins' },
]

function templateIcon(t: PlatformTemplate) {
  if (t.icon) return t.icon
  const fam = (t.os_family ?? t.category ?? '').toLowerCase()
  if (fam.includes('windows')) return '🪟'
  if (fam.includes('database') || t.name.includes('postgres')) return '🗄️'
  if (t.category === 'Appliance') return '📦'
  return '🐧'
}

export default function PlatformTemplates() {
  const toast = useToastContext()
  const [tier] = usePlatformDesktopTier()
  const [tab, setTab] = usePlatformTabState<TabId>(MARKETPLACE_TABS.map((t) => t.id), { defaultTab: 'templates' })
  const [rows, setRows] = useState<PlatformTemplate[]>([])
  const [fleetCatalog, setFleetCatalog] = useState<PlatformTemplate[]>([])
  const [plugins, setPlugins] = useState<MarketplacePlugin[]>([])
  const [pluginCategory, setPluginCategory] = useState<string>('All')
  const [pluginLoading, setPluginLoading] = useState(false)
  const [pluginPublishOpen, setPluginPublishOpen] = useState(false)
  const [pluginSlug, setPluginSlug] = useState('')
  const [pluginName, setPluginName] = useState('')
  const [pluginDesc, setPluginDesc] = useState('')
  const [pluginVersion, setPluginVersion] = useState('1.0.0')
  const [pluginAuthor, setPluginAuthor] = useState('')
  const [pluginFormCategory, setPluginFormCategory] = useState<string>('automation')
  const [pluginAction, setPluginAction] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  const [category, setCategory] = useState<string>('All')
  const [deploySheet, setDeploySheet] = useState<PlatformTemplate | null>(null)
  const [publishOpen, setPublishOpen] = useState(false)
  const [name, setName] = useState('ubuntu-24.04')
  const [version, setVersion] = useState('1.0.0')
  const [disk, setDisk] = useState('/var/lib/libvirt/images/ubuntu-24.04.qcow2')
  const [description, setDescription] = useState('Ubuntu 24.04 LTS with cloud-init')
  const [tplCategory, setTplCategory] = useState('Linux')
  const [featured, setFeatured] = useState(false)
  const [deployName, setDeployName] = useState('app-01')
  const [deployHostname, setDeployHostname] = useState('app-01')
  const [cloudUser, setCloudUser] = useState('ubuntu')
  const [cloudPass, setCloudPass] = useState('')
  const [cloudKey, setCloudKey] = useState('')
  const cloudKeyFileRef = useRef<HTMLInputElement>(null)
  const [deploying, setDeploying] = useState(false)
  const [sharing, setSharing] = useState<PlatformTemplate | null>(null)
  const [blockedForDefault, setBlockedForDefault] = useState(false)
  const [publishing, setPublishing] = useState(false)
  const [readiness, setReadiness] = useState<TemplateReadiness | null>(null)
  const [readinessLoading, setReadinessLoading] = useState(false)
  const [missingImages, setMissingImages] = useState<Awaited<ReturnType<typeof listMissingTemplateImages>> | null>(null)
  const [search, setSearch] = useState('')
  const [pluginSearch, setPluginSearch] = useState('')

  const loadReadiness = useCallback(async (t: PlatformTemplate) => {
    setReadinessLoading(true)
    setReadiness(null)
    try {
      setReadiness(await getTemplateReadiness(t.name, t.version))
    } catch {
      setReadiness({
        ready: false,
        disk_exists: false,
        host_online: 0,
        auto_fetch: false,
        remediation: 'Could not check readiness',
        source_disk: t.source_disk,
        cloud_init: t.cloud_init,
      })
    } finally {
      setReadinessLoading(false)
    }
  }, [])

  useEffect(() => {
    if (deploySheet) void loadReadiness(deploySheet)
    else setReadiness(null)
  }, [deploySheet, loadReadiness])

  useEffect(() => {
    if (!deploySheet) return
    setCloudUser(cloudInitUserForOs(deploySheet.name))
    setDeployName(`${deploySheet.name.split('-')[0] ?? 'app'}-01`)
    setDeployHostname(`${deploySheet.name.split('-')[0] ?? 'app'}-01`)
  }, [deploySheet])

  // Templates deploy from this page into the "default" project, which a private image may not allow.
  useEffect(() => {
    setBlockedForDefault(false)
    if (deploySheet?.visibility !== 'private' || deploySheet.project === 'default') return
    let live = true
    listImageShares(deploySheet.name, deploySheet.version)
      .then((shares) => { if (live) setBlockedForDefault(!shares.includes('default')) })
      .catch(() => {}) // the controller still checks on deploy
    return () => { live = false }
  }, [deploySheet])

  const load = useCallback(async (trySeed = false) => {
    setError(null)
    setLoading(true)
    try {
      const [marketplace, fleet] = await Promise.all([
        listMarketplaceTemplates(),
        listPlatformTemplates().catch(() => [] as PlatformTemplate[]),
      ])
      let list = marketplace
      if (list.length === 0 && trySeed) {
        const r = await seedDefaultTemplates()
        list = r.templates
        if (r.inserted > 0) toast.success(`Loaded ${r.templates.length} default templates`)
      }
      setRows(list)
      setFleetCatalog(fleet)
      const missing = await listMissingTemplateImages().catch(() => null)
      setMissingImages(missing)
    } catch (e: unknown) {
      setError(formatUserError(e))
    } finally {
      setLoading(false)
    }
  }, [toast])

  useEffect(() => { void load(true) }, [load])

  const loadPlugins = useCallback(async () => {
    setPluginLoading(true)
    try {
      const r = await getMarketplacePlugins()
      setPlugins(r.plugins)
    } catch (e: unknown) {
      setError(formatUserError(e))
    } finally {
      setPluginLoading(false)
    }
  }, [])

  useEffect(() => {
    if (tab === 'plugins') void loadPlugins()
  }, [tab, loadPlugins])

  const filteredPlugins = useMemo(() => {
    let list = plugins
    if (pluginCategory !== 'All') list = list.filter((p) => p.category === pluginCategory)
    const q = pluginSearch.trim().toLowerCase()
    if (q) list = list.filter((p) => p.name.toLowerCase().includes(q) || p.slug.toLowerCase().includes(q))
    return list
  }, [plugins, pluginCategory, pluginSearch])

  const togglePlugin = async (p: MarketplacePlugin) => {
    setPluginAction(p.slug)
    try {
      const r = p.installed
        ? await uninstallMarketplacePlugin(p.slug)
        : await installMarketplacePlugin(p.slug)
      toast.success(r.summary)
      await loadPlugins()
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    } finally {
      setPluginAction(null)
    }
  }

  const filtered = useMemo(() => {
    let list = rows
    if (category !== 'All') list = list.filter((t) => (t.category ?? 'Linux') === category)
    const q = search.trim().toLowerCase()
    if (q) {
      list = list.filter((t) =>
        t.name.toLowerCase().includes(q)
        || t.version.toLowerCase().includes(q)
        || (t.description?.toLowerCase().includes(q) ?? false),
      )
    }
    return list
  }, [rows, category, search])

  const deploy = async (t: PlatformTemplate, vmName: string) => {
    setDeploying(true)
    try {
      const r = await createFromTemplate({
        template_ref: `${t.name}@${t.version}`,
        name: vmName,
        template_vars: {
          hostname: deployHostname || vmName,
          name: vmName,
        },
        cloud_init_user: cloudUser.trim() || undefined,
        cloud_init_password: cloudPass || undefined,
        cloud_init_ssh_pubkey: cloudKey || undefined,
      })
      toastQueuedOperation(toast, `Deploying ${vmName} from ${t.name}`, r.task_id, tier)
      setDeploySheet(null)
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    } finally {
      setDeploying(false)
    }
  }

  const publishProblem = templatePublishProblem(name, version, disk)
  const deployNameProblem = vmNameProblem(deployName)
  const add = async () => {
    if (publishProblem || publishing) return
    setPublishing(true)
    try {
      await createTemplate({
        name: name.trim(),
        version: version.trim(),
        source_disk: disk.trim(),
        cloud_init: true,
        os_family: tplCategory === 'Windows' ? 'windows' : 'linux',
        category: tplCategory,
        description,
        featured,
        marketplace: true,
      })
      toast.success('Template published')
      setPublishOpen(false)
      await load(false)
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    } finally {
      setPublishing(false)
    }
  }

  const pluginProblem = pluginPublishProblem(pluginSlug, pluginName, pluginVersion, pluginAuthor)
  const cloudUserIssue = cloudUserProblem(cloudUser, cloudPass, cloudKey)
  const publishPlugin = async () => {
    if (pluginProblem) return
    try {
      await publishMarketplacePlugin({
        slug: pluginSlug.trim(),
        name: pluginName.trim(),
        category: pluginFormCategory,
        description: pluginDesc.trim(),
        version: pluginVersion.trim(),
        author: pluginAuthor.trim(),
      })
      toast.success('Plugin published')
      setPluginPublishOpen(false)
      await loadPlugins()
    } catch (e: unknown) {
      toast.error(formatUserError(e))
    }
  }

  return (
    <PlatformPageChrome
      eyebrow="Platform"
      error={error}
      onErrorRetry={() => void load(false)}
      loading={loading && rows.length === 0}
      className="platform-readable apple-page--hero hub-page"
      title="Templates"
      subtitle={
        <span className="flex flex-col gap-1">
          <span className="text-[var(--text-muted)]">Ready-made images to deploy a virtual machine from.</span>
          {rows.length > 0 && platformStatSubtitle([
            { label: 'Templates', value: rows.length },
            { label: 'Featured', value: rows.filter((t) => t.featured).length },
            { label: 'Plugins', value: plugins.length },
          ])}
        </span>
      }
      icon={<Package className="w-6 h-6 text-[var(--text-muted)]" />}
      actions={
        <>
          {tab === 'templates' && (
            <>
              <button type="button" className="btn-primary text-sm flex items-center gap-1.5" onClick={() => setPublishOpen(true)}>
                <Plus className="w-4 h-4" /> Publish
              </button>
              <OverflowMenu label="More template actions">
                <button type="button" onClick={() => void seedDefaultTemplates().then((r) => { setRows(r.templates); toast.success(`Catalog: ${r.templates.length} templates`) }).catch((e) => toast.error(formatUserError(e)))}>
                  Restore defaults
                </button>
                <button
                  type="button"
                  title="Pull templates from the configured git repository"
                  onClick={() =>
                    void syncGitTemplates()
                      .then((r) => toast.success(`Synced ${r.synced} template(s) from git`))
                      .catch((e) => toast.error(formatUserError(e)))
                  }
                >
                  <GitBranch className="w-4 h-4" /> Sync git
                </button>
                <button
                  type="button"
                  title="Run the same sync your CI webhook triggers"
                  onClick={() =>
                    void syncGitTemplatesWebhook()
                      .then((r) => toast.success(`Webhook sync: ${r.synced} template(s)${r.source ? ` (${r.source})` : ''}`))
                      .catch((e) => toast.error(formatUserError(e)))
                  }
                >
                  <Upload className="w-4 h-4" /> Webhook sync
                </button>
              </OverflowMenu>
            </>
          )}
          <PlatformRefreshButton onClick={() => void (tab === 'plugins' ? loadPlugins() : load(false))} />
        </>
      }
      contentClassName="space-y-4"
    >
      <DetailTabs primary={MARKETPLACE_TABS} active={tab} onChange={setTab} />

      {tab === 'templates' && (
        <>
      {missingImages && missingImages.count > 0 && (
        <TemplateMissingImagesPanel
          summary={missingImages.summary}
          missing={missingImages.missing}
          autoFetchCount={missingImages.auto_fetch_count}
          onPrefetchQueued={() => void load(false)}
        />
      )}

      {!loading && rows.length === 0 && (
        <TahoeListEmpty
          icon={Package}
          title="No templates yet"
          description="Load the bundled Zyvor template catalog — Ubuntu, Debian, Windows, PostgreSQL, and more."
          primaryAction={{ label: 'Load default templates', onClick: () => void load(true) }}
        />
      )}

      {rows.length > 0 && (
        <>
          <TahoeToolbar
            search={search}
            onSearchChange={setSearch}
            placeholder="Search templates…"
          />
          <div className="chip-filters">
              <div className="flex flex-wrap gap-1">
                {CATEGORIES.map((c) => (
                  <button
                    key={c}
                    type="button"
                    onClick={() => setCategory(c)}
                    className={`px-3 py-1 rounded-full text-xs font-medium border transition-colors ${
                      category === c
                        ? 'bg-[var(--accent)] border-[var(--accent)] text-white'
                        : 'border-[var(--apple-hairline)] text-[var(--text-muted)] hover:border-[var(--border-strong)]'
                    }`}
                  >
                    {c}
                    {c !== 'All' && (
                      <span className="ml-1 opacity-60">
                        {rows.filter((t) => (t.category ?? 'Linux') === c).length}
                      </span>
                    )}
                  </button>
                ))}
              </div>
          </div>

          {filtered.length === 0 ? (
            <p className="text-center text-[var(--text-muted)] py-8">No templates match — try another category or search.</p>
          ) : (
            <TahoeTableWrap>
              <table className="apple-table w-full text-sm" aria-label="Templates">
                <thead>
                  <tr>
                    <th scope="col">Template</th>
                    <th scope="col">Category</th>
                    <th scope="col">Version</th>
                    <th scope="col">Status</th>
                    <th scope="col" className="text-right">Actions</th>
                  </tr>
                </thead>
                <tbody>
                  {filtered.map((t) => {
                    const approval = t.approval_status ?? 'approved'
                    return (
                      <tr key={t.id}>
                        <td>
                          <div className="flex items-center gap-2">
                            <span aria-hidden>{templateIcon(t)}</span>
                            <div>
                              <p className="font-medium">{t.name}{t.featured && <Star className={`w-3 h-3 inline ml-1 ${statusToneClass('warn')} fill-[var(--machina-status-warn)]`} />}</p>
                              <p className="text-xs text-[var(--text-muted)] line-clamp-2 max-w-md">{t.description || 'Golden image template'}</p>
                            </div>
                          </div>
                        </td>
                        <td className="text-xs text-[var(--text-muted)]">{t.category ?? 'Linux'}</td>
                        <td className="font-mono text-xs">{t.version}</td>
                        <td>
                          {approval !== 'approved' && (
                            <span className={`text-[10px] uppercase px-1.5 py-0.5 rounded ${statusBadgeClasses(approval === 'rejected' ? 'error' : 'warn')}`}>{approval}</span>
                          )}
                          {t.visibility === 'private' && <span className={`text-[10px] uppercase px-1.5 py-0.5 rounded ${statusBadgeClasses('info')}`}>Private</span>}
                          {t.auto_fetch && <span className="text-[10px] text-emerald-600 ml-1">Auto-fetch</span>}
                        </td>
                        <td className="text-right">
                          <div className="flex justify-end gap-1">
                            <button type="button" className="btn-primary text-xs" onClick={() => { setDeployName(`${t.name.split('-')[0]}-01`); setDeploySheet(t) }}>Deploy</button>
                            <OverflowMenu label={`More actions for ${t.name} ${t.version}`}>
                              <button type="button" onClick={() => setSharing(t)}>Sharing</button>
                              {approval === 'pending' && (
                                <>
                                  <button type="button" onClick={() => void approvePlatformTemplate(t.name, t.version, 'approved').then(() => load(false)).catch((e) => toast.error(formatUserError(e)))}>Approve</button>
                                  <button type="button" onClick={() => void approvePlatformTemplate(t.name, t.version, 'rejected').then(() => load(false)).catch((e) => toast.error(formatUserError(e)))}>Reject</button>
                                </>
                              )}
                            </OverflowMenu>
                          </div>
                        </td>
                      </tr>
                    )
                  })}
                </tbody>
              </table>
            </TahoeTableWrap>
          )}
        </>
      )}

      <MacSheet
        open={!!deploySheet}
        onClose={() => setDeploySheet(null)}
        title={deploySheet ? `Deploy ${deploySheet.name}` : 'Deploy'}
        subtitle={deploySheet?.description}
      >
        {deploySheet && (
          <div className="space-y-4">
            <div className="flex items-center gap-3">
              <span className="text-4xl">{templateIcon(deploySheet)}</span>
              <div>
                <p className="font-medium text-[var(--text-primary)]">{deploySheet.name}@{deploySheet.version}</p>
                <p className="text-xs text-[var(--text-muted)]">{deploySheet.category}</p>
              </div>
            </div>
            {blockedForDefault && (
              <p role="alert" className={`text-sm ${statusToneClass('warn')}`}>
                This template is private and not shared with the default project, which deploys from this page use. Share it with default first.
              </p>
            )}
            <VmWizardReadinessBanner
              loading={readinessLoading}
              readiness={readiness}
              templateName={deploySheet.name}
              templateVersion={deploySheet.version}
              onReadinessChange={setReadiness}
            />
            <label className="block text-sm">
              <span className="text-[var(--text-muted)]">VM name</span>
              <input className="input w-full mt-1" aria-invalid={deployNameProblem ? true : undefined} value={deployName} onChange={(e) => setDeployName(e.target.value)} />
              {deployNameProblem ? <span role="alert" className="block text-xs text-red-600 mt-1">{deployNameProblem}</span> : null}
            </label>
            <label className="block text-sm">
              <span className="text-[var(--text-muted)]">Hostname (substitutes <code className="text-xs">{'{{ hostname }}'}</code> in cloud-init)</span>
              <input className="input w-full mt-1" value={deployHostname} onChange={(e) => setDeployHostname(e.target.value)} placeholder={deployName} />
            </label>
            {deploySheet.cloud_init && (
              <>
                <p className="text-xs text-[var(--text-muted)]">
                  <Link to="/platform/cloud-init" className={hubLinkClasses()}>Cloud-Init</Link> — validate #cloud-config before deploy.
                </p>
                <label className="block text-sm">
                  <span className="text-[var(--text-muted)]">Cloud-init user</span>
                  <input className="input w-full mt-1" placeholder="Blank uses ubuntu" aria-invalid={cloudUserIssue ? true : undefined} value={cloudUser} onChange={(e) => setCloudUser(e.target.value)} />
                  {cloudUserIssue ? <span role="alert" className="block text-xs text-red-600 mt-1">{cloudUserIssue}</span> : null}
                </label>
                <label className="block text-sm">
                  <span className="text-[var(--text-muted)]">Password (optional)</span>
                  <input type="password" autoComplete="new-password" className="input w-full mt-1" value={cloudPass} onChange={(e) => setCloudPass(e.target.value)} />
                </label>
                <label className="block text-sm">
                  <span className="text-[var(--text-muted)]">SSH public key (optional)</span>
                  <textarea
                    className="input w-full mt-1 font-mono text-xs min-h-[4rem]"
                    placeholder="ssh-ed25519 AAAA… user@host"
                    value={cloudKey}
                    onChange={(e) => setCloudKey(e.target.value)}
                  />
                </label>
                <div className="flex flex-wrap items-center gap-2">
                  <input
                    ref={cloudKeyFileRef}
                    type="file"
                    accept=".pub,text/plain"
                    className="hidden"
                    onChange={(e) => readSshPubkeyFile(e.target.files?.[0], setCloudKey)}
                  />
                  <button
                    type="button"
                    className="btn-secondary text-xs inline-flex items-center gap-1"
                    onClick={() => cloudKeyFileRef.current?.click()}
                  >
                    <Upload className="w-3 h-3" /> Import public key (.pub)
                  </button>
                </div>
              </>
            )}
            <button type="button" className="btn-primary text-sm w-full flex items-center justify-center gap-2" disabled={deploying || Boolean(deployNameProblem) || Boolean(cloudUserIssue) || readinessLoading || (readiness != null && !readiness.ready)} onClick={() => void deploy(deploySheet, deployName.trim())}>
              {deploying ? <Loader2 className="w-4 h-4 animate-spin" /> : null}
              Deploy VM
            </button>
          </div>
        )}
      </MacSheet>

      <MacSheet
        open={!!sharing}
        onClose={() => setSharing(null)}
        title={sharing ? `Share ${sharing.name}@${sharing.version}` : 'Share'}
        subtitle="Which projects may launch machines from this template."
      >
        {sharing && (
          <ImageSharing
            key={sharing.id}
            image={{ name: sharing.name, version: sharing.version, visibility: sharing.visibility, project: sharing.project ?? '' }}
            onVisibilityChange={(visibility) => setRows((list) => list.map((r) => (r.id === sharing.id ? { ...r, visibility } : r)))}
          />
        )}
      </MacSheet>

      <MacSheet open={publishOpen} onClose={() => setPublishOpen(false)} title="Publish template" subtitle="Add a golden image to the marketplace." wide>
        <div className="grid gap-3 md:grid-cols-2">
          <input aria-label="Template name" className="input" placeholder="name" value={name} onChange={(e) => setName(e.target.value)} />
          <input aria-label="Template version" className="input" placeholder="version" value={version} onChange={(e) => setVersion(e.target.value)} />
          <input aria-label="Source disk path" className="input md:col-span-2" placeholder="source disk path" value={disk} onChange={(e) => setDisk(e.target.value)} />
          <input aria-label="Description" className="input md:col-span-2" placeholder="description" value={description} onChange={(e) => setDescription(e.target.value)} />
          <select aria-label="Template category" className="input" value={tplCategory} onChange={(e) => setTplCategory(e.target.value)}>
            {CATEGORIES.filter((c) => c !== 'All').map((c) => (
              <option key={c} value={c}>{c}</option>
            ))}
          </select>
          <label className="flex items-center gap-2 text-sm">
            <input type="checkbox" checked={featured} onChange={(e) => setFeatured(e.target.checked)} />
            Featured
          </label>
          {publishProblem && (name || disk) ? <p role="alert" className="text-xs text-red-600 md:col-span-2">{publishProblem}</p> : null}
          <button type="button" className="btn-primary text-sm md:col-span-2" disabled={Boolean(publishProblem) || publishing} onClick={() => void add()}>Publish to marketplace</button>
        </div>
      </MacSheet>
        </>
      )}

      {tab === 'plugins' && (
        <>
          <TahoeToolbar
            search={pluginSearch}
            onSearchChange={setPluginSearch}
            placeholder="Search plugins…"
            trailing={
              <div className="flex flex-wrap gap-1 pr-1">
                {PLUGIN_CATEGORIES.map((c) => (
                  <button
                    key={c}
                    type="button"
                    onClick={() => setPluginCategory(c)}
                    className={`px-3 py-1 rounded-full text-xs font-medium capitalize border transition-colors ${
                      pluginCategory === c
                        ? 'bg-[var(--accent)] border-[var(--accent)] text-white'
                        : 'border-[var(--apple-hairline)] text-[var(--text-muted)] hover:border-[var(--border-strong)]'
                    }`}
                  >
                    {c}
                  </button>
                ))}
                <button type="button" className="btn-secondary text-xs ml-1" onClick={() => setPluginPublishOpen(true)}>Publish plugin</button>
              </div>
            }
          />
          {pluginLoading && plugins.length === 0 ? (
            <p className="text-sm text-[var(--text-muted)] flex items-center gap-2"><Loader2 className="w-4 h-4 animate-spin" /> Loading plugins…</p>
          ) : filteredPlugins.length === 0 ? (
            <TahoeListEmpty icon={Package} title="No plugins" description="Publish or install integration modules from the marketplace." />
          ) : (
            <TahoeTableWrap>
              <table className="apple-table w-full text-sm" aria-label="Platform plugins">
                <thead>
                  <tr>
                    <th scope="col">Plugin</th>
                    <th scope="col">Category</th>
                    <th scope="col">Version</th>
                    <th scope="col">Author</th>
                    <th scope="col" className="text-right">Actions</th>
                  </tr>
                </thead>
                <tbody>
                  {filteredPlugins.map((p) => (
                    <tr key={p.id}>
                      <td>
                        <p className="font-medium flex items-center gap-2">
                          <Package className="w-4 h-4 text-[var(--accent)]" /> {p.name}
                          {p.featured && <Star className={`w-3 h-3 ${statusToneClass('warn')}`} />}
                        </p>
                        <p className="text-xs text-[var(--text-muted)]">{p.description}</p>
                      </td>
                      <td className="capitalize text-xs">{p.category}</td>
                      <td className="font-mono text-xs">{p.version}</td>
                      <td className="text-xs text-[var(--text-muted)]">{p.author}</td>
                      <td className="text-right">
                        <button
                          type="button"
                          className={p.installed ? 'btn-secondary text-xs' : 'btn-primary text-xs'}
                          disabled={pluginAction === p.slug}
                          onClick={() => void togglePlugin(p)}
                        >
                          {pluginAction === p.slug ? <Loader2 className="w-3 h-3 animate-spin inline" /> : p.installed ? 'Uninstall' : 'Install'}
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </TahoeTableWrap>
          )}
        </>
      )}
      <MacSheet open={pluginPublishOpen} onClose={() => setPluginPublishOpen(false)} title="Publish plugin" subtitle="Register a marketplace integration module.">
        <div className="grid gap-3 md:grid-cols-2">
          <input aria-label="Plugin slug" className="input text-sm" placeholder="slug" value={pluginSlug} onChange={(e) => setPluginSlug(e.target.value)} />
          <input aria-label="Plugin name" className="input text-sm" placeholder="Name" value={pluginName} onChange={(e) => setPluginName(e.target.value)} />
          <input aria-label="Plugin description" className="input text-sm md:col-span-2" placeholder="Description" value={pluginDesc} onChange={(e) => setPluginDesc(e.target.value)} />
          <input aria-label="Plugin version" className="input text-sm" placeholder="Version" value={pluginVersion} onChange={(e) => setPluginVersion(e.target.value)} />
          <input aria-label="Plugin author" className="input text-sm" placeholder="Author" value={pluginAuthor} onChange={(e) => setPluginAuthor(e.target.value)} />
          <select aria-label="Plugin category" className="input text-sm md:col-span-2" value={pluginFormCategory} onChange={(e) => setPluginFormCategory(e.target.value)}>
            {PLUGIN_CATEGORIES.filter((c) => c !== 'All').map((c) => <option key={c} value={c}>{c}</option>)}
          </select>
          {pluginProblem && (pluginSlug || pluginName || pluginVersion || pluginAuthor) ? <p role="alert" className="text-xs text-red-600 md:col-span-2">{pluginProblem}</p> : null}
          <button type="button" className="btn-primary text-sm md:col-span-2" disabled={Boolean(pluginProblem)} onClick={() => void publishPlugin()}>Publish</button>
        </div>
      </MacSheet>
    </PlatformPageChrome>
  )
}
