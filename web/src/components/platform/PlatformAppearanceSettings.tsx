// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useState } from 'react'
import { MacSettingsGroup, MacSettingsGroupBody } from './mac/PlatformMacUi'
import { getFleetGeneral, type FleetGeneralOverview } from '../../api/platform'
import { usePlatformDesktopTier } from '../../hooks/usePlatformDesktopTier'
import PlatformDesktopTierPicker from './PlatformDesktopTierPicker'
import { useTheme, type AppTheme } from '../../contexts/ThemeContext'

const THEME_OPTIONS: { value: AppTheme; label: string; description: string; preview: string }[] = [
  {
    value: 'light',
    label: 'Apple',
    description: 'Default — apple.com white paper (#f5f5f7) with #0071e3 accents',
    preview: 'bg-[#f5f5f7]',
  },
  {
    value: 'dark',
    label: 'Dark',
    description: 'Flat black canvas with #0071e3 accents — matches Netra',
    preview: 'bg-black',
  },
]

export default function PlatformAppearanceSettings() {
  const [general, setGeneral] = useState<FleetGeneralOverview | null>(null)
  const [tier, setTier] = usePlatformDesktopTier()
  const { theme, setTheme } = useTheme()

  useEffect(() => {
    void getFleetGeneral().then(setGeneral).catch(() => setGeneral(null))
  }, [])

  return (
    <>
      {general && (
        <MacSettingsGroup title="Fleet summary">
          <MacSettingsGroupBody>
            <p className="text-sm text-[var(--text-secondary)] leading-relaxed">{general.summary}</p>
            <div className="grid gap-2 sm:grid-cols-3 text-sm text-[var(--text-muted)]">
              <div>Cluster: <span className="text-[var(--text-primary)]">{general.cluster_name ?? '—'}</span></div>
              <div>Controller: <span className="text-[var(--text-primary)]">{general.controller_version ?? '—'}</span></div>
              <div>VMs: <span className="text-[var(--text-primary)]">{general.vm_count ?? '—'}</span></div>
            </div>
          </MacSettingsGroupBody>
        </MacSettingsGroup>
      )}

      <MacSettingsGroup title="Desktop density">
        <MacSettingsGroupBody>
          <PlatformDesktopTierPicker tier={tier} onChange={setTier} />
          <p className="text-xs text-[var(--text-muted)] leading-relaxed">
            Normal hides the status strip and most menu entries. Advanced restores the full fleet surface.
          </p>
        </MacSettingsGroupBody>
      </MacSettingsGroup>

      <MacSettingsGroup title="Appearance">
        <MacSettingsGroupBody>
          <div>
            <p className="text-sm text-[var(--text-secondary)] leading-relaxed mb-3">Color theme — applies everywhere across the platform.</p>
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
              {THEME_OPTIONS.map((opt) => (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() => setTheme(opt.value)}
                  className={`rounded-xl border p-3 text-left transition ${
                    theme === opt.value
                      ? 'border-[var(--accent)] ring-1 ring-[color-mix(in_srgb,var(--accent)_35%,transparent)]'
                      : 'border-white/[0.08] hover:border-white/20'
                  }`}
                >
                  <div className={`h-12 rounded-lg mb-2 ${opt.preview}`} />
                  <p className="text-xs font-medium text-[var(--text-primary)]">{opt.label}</p>
                  <p className="text-[11px] text-[var(--text-muted)] leading-snug mt-0.5">{opt.description}</p>
                </button>
              ))}
            </div>
          </div>
        </MacSettingsGroupBody>
      </MacSettingsGroup>
    </>
  )
}
