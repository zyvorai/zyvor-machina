// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/**
 * Regenerates the README, docs and site screenshots from an invented fleet. No server, host or
 * password is involved. Run with `scripts/capture-screens.sh` (skipped in a normal test run).
 */
import { test } from '@playwright/test'
import type { Page, Route } from '@playwright/test'
import { mockPlatformApi } from './platformMock'
import { sampleRoutes } from './sampleFleet'

const out = process.env.CAPTURE_SCREENS_DIR ?? ''

const SHOTS: Array<{ name: string; path: string }> = [
  { name: 'dashboard', path: '/platform' },
  { name: 'vms', path: '/platform/vms' },
  { name: 'create', path: '/create' },
  { name: 'fleet-cloud', path: '/fleet-cloud' },
  { name: 'zyra', path: '/platform/zyra' },
  { name: 'native-ebpf', path: '/platform/zyra/security/native-bpf' },
  { name: 'security', path: '/platform/zeus/security' },
  { name: 'ha', path: '/platform/ha' },
]

async function serveSampleFleet(page: Page) {
  await mockPlatformApi(page, { tier: 'normal', hostMaintenanceMode: false })
  // Registered last, so these win over the test mock; anything not listed falls back to it.
  await page.route('**/api/v1/**', (route: Route) => {
    const url = new URL(route.request().url())
    const path = url.pathname.replace('/api/v1/platform/controller', '')
    const body = sampleRoutes(path)
    return body === undefined ? route.fallback() : route.fulfill({ json: body })
  })
  await page.route('**/fleet/mission**', (route) => route.fulfill({ json: sampleRoutes('/api/v1/fleet/mission') }))
}

test.describe('screenshots', () => {
  test.skip(!out, 'set CAPTURE_SCREENS_DIR to capture')
  test.use({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 2 })

  for (const theme of ['dark', 'light'] as const) {
    for (const shot of SHOTS) {
      test(`${shot.name} ${theme}`, async ({ page }) => {
        await page.addInitScript((t) => {
          localStorage.setItem('machina-theme-migrated-apple-light-v1', '1')
          localStorage.setItem('machina-theme', t)
        }, theme)
        await serveSampleFleet(page)
        await page.goto(shot.path)
        await page.waitForLoadState('networkidle').catch(() => {})
        await page.waitForTimeout(2500)
        await page.screenshot({ path: `${out}/${shot.name}-${theme}.png`, animations: 'disabled' })
      })
    }
  }
})
