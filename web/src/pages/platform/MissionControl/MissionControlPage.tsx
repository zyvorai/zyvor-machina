// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { fleetAlertCount } from '../../../utils/fleetAlerts'
import { useEffect, useMemo, useState } from 'react'
import { Link, useSearchParams } from 'react-router'
import PageLayout from '../../../components/PageLayout'
import { StructuredErrorBanner } from '../../../components/StructuredErrorBanner'
import { listMissingTemplateImages } from '../../../api/platform'
import { usePlatformDesktopTier } from '../../../hooks/usePlatformDesktopTier'
import { dispatchOpenSpotlight, SCROLL_GEOGRAPHY_EVENT } from '../../../utils/platformJarvisShell'
import MissionControlGeography from './MissionControlGeography'
import MissionControlHero from './MissionControlHero'
import MissionControlGetStarted from './MissionControlGetStarted'
import UpdateBanner from '../../../components/platform/UpdateBanner'
import { openQuickCreateVm } from '../../../hooks/usePlatformVmCreate'
import MissionControlLaunchpad from './MissionControlLaunchpad'
import MissionControlMachines from './MissionControlMachines'
import { useApps } from './useApps'
import { useMissionControlFleet } from './useMissionControlFleet'
import EnterpriseSecurityStrip from '../../../components/platform/EnterpriseSecurityStrip'

export default function MissionControlPage() {
  const [tier] = usePlatformDesktopTier()
  const state = useMissionControlFleet()
  const [searchParams] = useSearchParams()
  const [missingImagesCount, setMissingImagesCount] = useState(0)
  const [geoExpanded, setGeoExpanded] = useState(searchParams.get('mission') === '1')

  useEffect(() => {
    void listMissingTemplateImages()
      .then((r) => setMissingImagesCount(r.missing?.length ?? 0))
      .catch(() => setMissingImagesCount(0))
  }, [])

  useEffect(() => {
    const onGeo = () => {
      setGeoExpanded(true)
      requestAnimationFrame(() => document.getElementById('geography')?.scrollIntoView({ behavior: 'smooth' }))
    }
    window.addEventListener(SCROLL_GEOGRAPHY_EVENT, onGeo)
    return () => window.removeEventListener(SCROLL_GEOGRAPHY_EVENT, onGeo)
  }, [])

  useEffect(() => {
    if (searchParams.get('mission') === '1') {
      setGeoExpanded(true)
      requestAnimationFrame(() => {
        document.getElementById('geography')?.scrollIntoView({ behavior: 'smooth' })
      })
    }
  }, [searchParams])

  const apps = useApps()

  const warnings = useMemo(
    () => fleetAlertCount(state.hosts.length - state.onlineHosts, state.failedTasks, state.notices),
    [state.hosts.length, state.onlineHosts, state.failedTasks, state.notices],
  )

  return (
    <PageLayout
      compact
      hideHeader
      className="!space-y-0 w-full"
      contentClassName="mission-control-page w-full max-w-none px-0 pb-[calc(var(--dock-height,4.25rem)+1.5rem)] pt-0"
    >
      <div className="mission-control-root apple-story-stack w-full" data-testid="mission-control-page">
        {state.error && (
          <div className="apple-section apple-section--tight space-y-3">
            {/* One Retry for the page: the Machines panel below owns it, so the failure is never
                offered two buttons that do the same thing. */}
            <StructuredErrorBanner error={{ message: state.error }} />
          </div>
        )}

        {state.notConfigured && (
          <div className="apple-section apple-section--tight" data-testid="platform-not-configured">
            <p className="apple-lede">
              Fleet features need machina-controller. On a daemon-only install, set MACHINA_PLATFORM_AUTH in
              /etc/default/machina-daemon (see the admin configuration guide) and restart machina-daemon.
            </p>
          </div>
        )}

        <MissionControlHero state={state} apps={apps} warnings={warnings} onCreateVm={openQuickCreateVm} />

        <UpdateBanner />

        <MissionControlMachines state={state} apps={apps} missingImagesCount={missingImagesCount} />

        <MissionControlGetStarted state={state} onCreateVm={openQuickCreateVm} />

        {tier === 'advanced' && (
          <div className="apple-section apple-section--tight">
            <EnterpriseSecurityStrip />
          </div>
        )}

        {state.attentionMode && (
          <section className="apple-section apple-section--tight" data-testid="attention-remediation">
            <p className="apple-eyebrow">Attention</p>
            <h2 className="apple-display apple-display--sm">Remediate</h2>
            <nav className="apple-cta-row">
              <Link to="/platform/vms?folder=unprotected" className="apple-text-link">Fix backups ›</Link>
              <Link to="/platform/vms?folder=guest_agent_missing" className="apple-text-link">Guest agents ›</Link>
              <Link to="/platform/vms?folder=needs_attention" className="apple-text-link">Stopped VMs ›</Link>
              <button type="button" className="apple-text-link" onClick={() => dispatchOpenSpotlight('diagnose fleet attention items')}>
                Ask Zyra ›
              </button>
            </nav>
          </section>
        )}

        <MissionControlLaunchpad />

        <div className="apple-section apple-section--tight">
          <MissionControlGeography expanded={geoExpanded} onToggle={() => setGeoExpanded((v) => !v)} />
        </div>
      </div>

    </PageLayout>
  )
}
