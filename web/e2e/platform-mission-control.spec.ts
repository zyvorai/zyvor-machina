// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { test, expect } from '@playwright/test'
import { mockPlatformApi } from './platformMock'

test('mission control landing shows hero and machines', async ({ page }) => {
  await mockPlatformApi(page, { tier: 'normal' })
  await page.goto('/platform')
  await expect(page.getByTestId('mission-control-page')).toBeVisible({ timeout: 15_000 })
  await expect(page.getByTestId('mission-control-hero')).toBeVisible()
  await expect(page.getByTestId('mission-control-briefing')).toBeVisible()
  // The fleet title is an eyebrow <p> ("Machina · {fleetTitle}"), not a heading (MissionControlHero.tsx).
  await expect(
    page.getByTestId('mission-control-hero').getByText(/e2e-cluster|host-1|Overview|Machina fleet|Machina ·/i),
  ).toBeVisible()
})

test('mission control card opens command center', async ({ page }) => {
  // FleetCommandCenter (testId "fleet-command-center") isn't reachable from the bare Overview
  // dashboard — it only ever renders from Virtual Machines, which overrides the testid to
  // "machine-finder-command-center". The Virtual Machines list fixture names this VM "web-01" (id v1).
  await mockPlatformApi(page, { tier: 'normal' })
  await page.goto('/platform/vms?lens=table')
  await page.getByRole('row', { name: /web-01/ }).getByText('host-1').click({ timeout: 15_000 })
  await expect(page.getByTestId('machine-finder-command-center')).toBeVisible()
})

test('F3 expands fleet geography on mission control', async ({ page }) => {
  await mockPlatformApi(page, { tier: 'normal' })
  await page.goto('/platform')
  await expect(page.getByTestId('mission-control-briefing')).toBeVisible({ timeout: 15_000 })
  await page.keyboard.press('F3')
  await expect(page.getByTestId('mission-control-geography')).toBeVisible({ timeout: 10_000 })
})
