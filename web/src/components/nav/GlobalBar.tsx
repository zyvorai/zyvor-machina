// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { Link, useLocation, useNavigate } from 'react-router'
import { Plus, Search, Sparkles } from 'lucide-react'
import { useAuth } from '../../contexts/AuthContext'
import { useAi } from '../../contexts/AiContext'
import { useTheme } from '../../contexts/ThemeContext'
import { usePlatformInfo } from '../../contexts/PlatformInfoContext'
import { ASK_ZYRA_LABEL } from '../../config/aiBrand'
import { useFleetDesktop } from '../../hooks/useFleetDesktop'
import { usePlatformDesktopTier } from '../../hooks/usePlatformDesktopTier'
import PlatformControlCenter from '../platform/PlatformControlCenter'
import { integrationNavItems } from '../../utils/platformIntegrationsNav'
import { menubarProductGroupsForTier, type MenubarProductGroup } from '../../utils/platformMacMenus'
import { navItemActive } from '../../utils/routes'
import { useNavFacts } from '../../hooks/useNavFacts'
import { menuHiddenPaths, withoutPaths } from '../../utils/navAvailability'
import { navBlurb } from '../../utils/navBlurbs'
import {
  PLATFORM_DESKTOP_TIER_LABELS,
} from '../../utils/platformDesktopTier'
import { dispatchOpenMissionControl } from '../platform/mac/MissionControlContext'
import { CLOSE_PLATFORM_MENUS_EVENT, dispatchOpenSpotlight, OPEN_SPOTLIGHT_EVENT } from '../../utils/platformJarvisShell'
import { dispatchOpenHelp } from '../../utils/openHelp'
import { failedTasksHref } from '../../utils/platformHubLinks'
import { openQuickCreateVm } from '../../hooks/usePlatformVmCreate'

const FLYOUT_CLOSE_DELAY_MS = 650

export default function GlobalBar({ onBurger, needsAttention = 0 }: { onBurger: () => void; needsAttention?: number }) {
  const navigate = useNavigate()
  const location = useLocation()
  const { username, logout } = useAuth()
  const { openCopilot } = useAi()
  const { info } = usePlatformInfo()
  const [tier, setTier] = usePlatformDesktopTier()
    const { desktop } = useFleetDesktop(true, 60_000)

  const [openGroup, setOpenGroup] = useState<string | null>(null)
  const closeTimer = useRef<number | null>(null)
  const triggerEls = useRef<Record<string, HTMLElement | null>>({})
  const openGroupRef = useRef<string | null>(null)
  openGroupRef.current = openGroup

  const facts = useNavFacts()
  const groups = useMemo(
    () => withoutPaths(menubarProductGroupsForTier(tier, integrationNavItems(info)), menuHiddenPaths(facts)),
    [tier, info, facts],
  )

  const cancelClose = useCallback(() => {
    if (closeTimer.current !== null) {
      window.clearTimeout(closeTimer.current)
      closeTimer.current = null
    }
  }, [])

  const enter = useCallback((id: string) => {
    cancelClose()
    setOpenGroup(id)
  }, [cancelClose])

  const scheduleClose = useCallback(() => {
    cancelClose()
    closeTimer.current = window.setTimeout(() => setOpenGroup(null), FLYOUT_CLOSE_DELAY_MS)
  }, [cancelClose])

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return
      const id = openGroupRef.current
      if (!id) return
      setOpenGroup(null)
      // Give focus back to what opened the menu so keyboard users do not lose their place.
      triggerEls.current[id]?.focus()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  useEffect(() => {
    const dismiss = () => setOpenGroup(null)
    window.addEventListener(OPEN_SPOTLIGHT_EVENT, dismiss)
    window.addEventListener(CLOSE_PLATFORM_MENUS_EVENT, dismiss)
    return () => {
      window.removeEventListener(OPEN_SPOTLIGHT_EVENT, dismiss)
      window.removeEventListener(CLOSE_PLATFORM_MENUS_EVENT, dismiss)
    }
  }, [])

  useEffect(() => {
    setOpenGroup(null)
  }, [location.pathname])

  // Five entries in the bar. AI has its own button, and administration plus this host sit under Account.
  const barGroups = ['workloads', 'infra', 'cloud', 'secure', 'ops'].flatMap((id) => groups.filter((g) => g.id === id))
  const aiGroup = groups.find((g) => g.id === 'zyra')
  const account: MenubarProductGroup = {
    id: 'account',
    compact: 'Account',
    sections: groups.filter((g) => g.id === 'admin' || g.id === 'host').flatMap((g) => g.sections.map((s) => ({ ...s, label: s.label ?? g.compact }))),
  }
  const activeGroup = openGroup === 'account' ? account : groups.find((g) => g.id === openGroup) ?? null
  const { theme, cycleTheme } = useTheme()

  const done = (run: () => void) => () => { setOpenGroup(null); run() }
  const actions: FlyoutAction[] =
    openGroup === 'zyra'
      ? [{ label: ASK_ZYRA_LABEL, run: done(openCopilot) }]
      : openGroup === 'account'
        ? [
            { label: 'Platform guide…', run: done(() => dispatchOpenHelp('platform')) },
            { label: 'Keyboard shortcuts', run: done(() => dispatchOpenHelp('shortcuts')) },
            { label: 'About Machina…', run: done(() => dispatchOpenHelp('about')) },
            { label: 'Fleet Map', run: done(dispatchOpenMissionControl) },
            ...(['normal', 'power', 'advanced'] as const).map((t) => ({ label: PLATFORM_DESKTOP_TIER_LABELS[t], checked: tier === t, run: () => setTier(t) })),
            { label: 'Sign Out', run: done(() => void logout()) },
          ]
        : []

  return (
    <>
      <header
        className="gnb-bar"
        onMouseLeave={scheduleClose}
        onBlur={(e) => {
          // Tabbing out of the bar and its open menu closes the menu.
          // The Machina menu is portaled to <body> but React still bubbles its blur events here, so
          // moving focus from its trigger onto one of its items must not count as leaving.
          const to = e.relatedTarget as Element | null
          if (to?.closest?.('.mac-menu-panel')) return
          if (openGroup && !e.currentTarget.contains(to)) setOpenGroup(null)
        }}
      >
        <div className="gnb-bar-inner">
          <button type="button" className="gnb-icon-btn gnb-burger" aria-label="Open navigation menu" onClick={onBurger}>
            <span className="gnb-burger-lines" aria-hidden />
          </button>

          <div className="gnb-brand">
            <Link to="/platform" className="gnb-brand-mark" title="Machina home" aria-label="Machina home">
              <img src="/zyvor-logomark.svg" width={22} height={22} alt="" className="gnb-logomark" />
              <span className="gnb-wordmark">Machina</span>
            </Link>
          </div>

          <nav className="gnb-nav" aria-label="Primary">
            {barGroups.map((group) => (
              <button
                key={group.id}
                type="button"
                ref={(el) => { triggerEls.current[group.id] = el }}
                className="gnb-nav-item"
                aria-current={group.sections.some((sec) => sec.items.some((item) => navItemActive({ to: item.to, label: item.label, icon: null }, location.pathname, location.search))) ? 'true' : undefined}
                aria-haspopup="true"
                aria-expanded={openGroup === group.id}
                aria-controls={openGroup === group.id ? `gnb-flyout-${group.id}` : undefined}
                onMouseEnter={() => enter(group.id)}
                // Opening on focus would open a menu for every Tab stop along the bar, so keyboard users
                // open one with Enter/Space (click) or ArrowDown, which also moves into the menu.
                onKeyDown={(e) => {
                  if (e.key !== 'ArrowDown') return
                  e.preventDefault()
                  enter(group.id)
                  window.setTimeout(() => document.querySelector<HTMLElement>(`#gnb-flyout-${group.id} .gnb-flyout-link`)?.focus(), 0)
                }}
                // Just open, don't toggle: `onMouseEnter` already opens the flyout as the pointer
                // arrives, so a real click's toggle would immediately close what hover just opened
                // — a mouse user could never click-open a group. Closing already has its own paths
                // (Escape, the scrim, `onMouseLeave` via scheduleClose, route change).
                onClick={() => enter(group.id)}
              >
                {group.compact}
                {group.id === 'workloads' && needsAttention > 0 ? <i className="gnb-attn" title={`${needsAttention} ${needsAttention === 1 ? 'needs' : 'need'} attention`} aria-label={`${needsAttention} ${needsAttention === 1 ? 'needs' : 'need'} attention`} /> : null}
              </button>
            ))}
          </nav>

          <div className="gnb-right">
            {desktop ? (
              <span className="gnb-live" title={`${desktop.hosts_online}/${desktop.hosts_total} hosts online`}>
                <i />Live
              </span>
            ) : null}
            {desktop && desktop.failed_tasks_24h > 0 ? (
              <Link to={failedTasksHref()} className="gnb-tasks" title="Tasks that failed in the last 24 hours">
                <i />{desktop.failed_tasks_24h} failed task{desktop.failed_tasks_24h === 1 ? '' : 's'}
              </Link>
            ) : null}
            <button type="button" className="gnb-icon-btn" aria-label="Search" title="Search  ⌘K" aria-keyshortcuts="Meta+K Control+K" onClick={() => dispatchOpenSpotlight()}>
              <Search size={17} />
            </button>
            <PlatformControlCenter />
            <button type="button" ref={(el) => { triggerEls.current.zyra = el }} className="gnb-text-btn" aria-haspopup="true" aria-expanded={openGroup === 'zyra'} onClick={() => (aiGroup ? enter('zyra') : openCopilot())}>
              <Sparkles size={15} aria-hidden />AI
            </button>
            <button type="button" className="gnb-text-btn" onClick={cycleTheme}>
              {theme === 'dark' ? 'Light' : 'Dark'}
            </button>
            <button type="button" className="gnb-new-vm" onClick={() => openQuickCreateVm()}>
              <Plus size={14} />New VM
            </button>
            <button type="button" ref={(el) => { triggerEls.current.account = el }} className="gnb-avatar" aria-label="Account" title={username || 'Account'} aria-haspopup="true" aria-expanded={openGroup === 'account'} onClick={() => enter('account')}>
              {(username || 'U').slice(0, 1).toUpperCase()}
            </button>
          </div>
        </div>

        {activeGroup ? (
          <GlobalBarFlyout
            group={activeGroup}
            actions={actions}
            pathname={location.pathname}
            search={location.search}
            onEnter={() => enter(activeGroup.id)}
            onLeave={scheduleClose}
            onNavigate={(to) => { navigate(to); setOpenGroup(null) }}
          />
        ) : null}
      </header>
      {activeGroup ? <div className="gnb-scrim" onClick={() => setOpenGroup(null)} /> : null}
    </>
  )
}

type FlyoutAction = { label: string; run: () => void; checked?: boolean }

function GlobalBarFlyout({
  group,
  actions,
  pathname,
  search,
  onEnter,
  onLeave,
  onNavigate,
}: {
  group: MenubarProductGroup
  actions: FlyoutAction[]
  pathname: string
  search: string
  onEnter: () => void
  onLeave: () => void
  onNavigate: (to: string) => void
}) {
  return (
    <div
      id={`gnb-flyout-${group.id}`}
      className={`gnb-flyout gnb-flyout-${group.id === 'account' ? 'account' : 'menu'}`}
      role="group"
      aria-label={`${group.compact} menu`}
      onMouseEnter={onEnter}
      onMouseLeave={onLeave}
      onKeyDown={(e) => {
        if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key)) return
        const links = Array.from(e.currentTarget.querySelectorAll<HTMLElement>('.gnb-flyout-link'))
        if (links.length === 0) return
        e.preventDefault()
        const i = links.indexOf(document.activeElement as HTMLElement)
        const next = e.key === 'Home' ? 0 : e.key === 'End' ? links.length - 1 : e.key === 'ArrowDown' ? (i + 1) % links.length : (i - 1 + links.length) % links.length
        links[next]?.focus()
      }}
    >
      <div className="gnb-flyout-inner">
        <div className="gnb-flyout-sections">
          {actions.length > 0 ? (
            <div className="gnb-flyout-section" role="group" aria-label={group.id === 'account' ? 'You' : 'Ask'}>
              <div className="gnb-flyout-list">
                {actions.map((a) => (
                  <button key={a.label} type="button" className="gnb-flyout-link" aria-pressed={a.checked} onClick={a.run}>
                    <span className="gnb-flyout-label">{a.label}{a.checked ? ' ✓' : ''}</span>
                  </button>
                ))}
              </div>
            </div>
          ) : null}
          {group.sections.map((section, i) => (
            <div className="gnb-flyout-section" key={section.label || `${group.id}-${i}`} role="group" aria-label={section.label || undefined}>
              {section.label ? <p className="gnb-flyout-section-label" aria-hidden>{section.label}</p> : null}
              <div className="gnb-flyout-list">
                {section.items.map((item) => {
                  const active = navItemActive({ to: item.to, label: item.label, icon: null }, pathname, search)
                  return (
                    <button
                      key={item.to}
                      type="button"
                      className={`gnb-flyout-link ${active ? 'gnb-flyout-link-active' : ''}`}
                      data-to={item.to}
                      aria-current={active ? 'page' : undefined}
                      onClick={() => onNavigate(item.to)}
                    >
                      <span className="gnb-flyout-label">{item.label}</span>
                      {navBlurb(item.to) ? <span className="gnb-flyout-blurb">{navBlurb(item.to)}</span> : null}
                    </button>
                  )
                })}
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  )
}
