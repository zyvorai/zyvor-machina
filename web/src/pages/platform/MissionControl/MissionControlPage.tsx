// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useState } from 'react'
import { useSearchParams } from 'react-router'
import PageLayout from '../../../components/PageLayout'
import { listMissingTemplateImages } from '../../../api/platform'
import { SCROLL_GEOGRAPHY_EVENT } from '../../../utils/platformJarvisShell'
import MissionControlGeography from './MissionControlGeography'
import UpdateBanner from '../../../components/platform/UpdateBanner'
import { openQuickCreateVm } from '../../../hooks/usePlatformVmCreate'
import HostDashboard from '../../../components/clean/HostDashboard'
import FleetDashboard from '../../../components/clean/FleetDashboard'
import { useApps } from './useApps'
import { useMissionControlFleet } from './useMissionControlFleet'

export default function MissionControlPage() {
  const state = useMissionControlFleet()
  const [searchParams] = useSearchParams()
  const [missingImages, setMissingImages] = useState(0)
  // The map is only drawn when asked for (the shell's shortcut, or ?mission=1).
  const [geo, setGeo] = useState(searchParams.get('mission') === '1')
  const apps = useApps()

  useEffect(() => {
    void listMissingTemplateImages()
      .then((r) => setMissingImages(r.missing?.length ?? 0))
      .catch(() => setMissingImages(0))
  }, [])

  useEffect(() => {
    const onGeo = () => setGeo(true)
    window.addEventListener(SCROLL_GEOGRAPHY_EVENT, onGeo)
    return () => window.removeEventListener(SCROLL_GEOGRAPHY_EVENT, onGeo)
  }, [])

  useEffect(() => {
    if (searchParams.get('mission') === '1') setGeo(true)
  }, [searchParams])

  useEffect(() => {
    if (geo) document.getElementById('geography')?.scrollIntoView({ behavior: 'smooth' })
  }, [geo])

  return (
    <PageLayout compact hideHeader contentClassName="mission-control-page">
      <div data-testid="mission-control-page">
        {/* Daemon-only install: show this host instead of an empty fleet. */}
        {state.notConfigured ? (
          <HostDashboard onCreateVm={openQuickCreateVm} />
        ) : (
          <>
            <UpdateBanner />
            <FleetDashboard state={state} apps={apps} missingImages={missingImages} onCreateVm={openQuickCreateVm} />
            {geo && <MissionControlGeography expanded onToggle={() => setGeo(false)} />}
          </>
        )}
      </div>
    </PageLayout>
  )
}
