// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { test, expect } from '@playwright/test'
import { mockPlatformApi } from './platformMock'

// This file predates the shell unification (GlobalBar + SideNav, layouts/PlatformLayout.tsx).
// Two things it tested no longer exist: PlatformSidebar.tsx / PlatformJarvisBriefing.tsx are
// unimported dead code, and tier no longer hides the sidebar or swaps in a different dashboard
// shell — "Desktop tier no longer starves the menubar" (utils/platformMacMenus.ts) applies to the
// sidebar too. What each test actually verified — a briefing-chip action, the dashboard's search
// entry point, the Normal-tier launchpad's reduced density — is rewritten against current markup.

const recovery = (page: import('@playwright/test').Page) =>
  page.getByTestId('mission-control-launchpad').getByRole('link', { name: /Recovery/ })

test('Normal tier dashboard shows its shortcut cards and top bar', async ({ page }) => {
  await mockPlatformApi(page, { tier: 'normal' })
  await page.goto('/platform')
  await expect(page.getByTestId('mission-control-briefing')).toBeVisible({ timeout: 15_000 })
  await expect(recovery(page)).toBeVisible({ timeout: 15_000 })
  await expect(page.getByRole('navigation', { name: 'Primary' })).toBeVisible()
})

test('a dashboard shortcut card navigates to its target route', async ({ page }) => {
  await mockPlatformApi(page, { tier: 'normal' })
  await page.goto('/platform')
  await recovery(page).click()
  await expect(page).toHaveURL(/\/platform\/backups/, { timeout: 15_000 })
})

test('Jarvis shell search entry point visible on power tier dashboard', async ({ page }) => {
  await mockPlatformApi(page, { tier: 'power' })
  await page.goto('/platform')
  await expect(page.getByTestId('mission-control-briefing')).toBeVisible({ timeout: 15_000 })
  await expect(page.locator('.gnb-bar').getByRole('button', { name: 'Search' })).toBeVisible()
})

test('normal tier dashboard shows launchpad without fleet insights', async ({ page }) => {
  await mockPlatformApi(page, { tier: 'normal' })
  await page.goto('/platform')
  await expect(page.getByTestId('mission-control-launchpad')).toBeVisible({ timeout: 15_000 })
  await expect(page.getByTestId('platform-fleet-insights-toggle')).toHaveCount(0)
})
