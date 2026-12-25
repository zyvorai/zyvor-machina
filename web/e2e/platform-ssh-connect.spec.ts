// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { test, expect } from '@playwright/test'
import { mockPlatformApi } from './platformMock'

test.describe('Platform SSH connect dialog', () => {
  test.beforeEach(async ({ page }) => {
    await mockPlatformApi(page, { tier: 'power' })
  })

  test('VM detail SSH shows NAT banner and expose action', async ({ page }) => {
    await page.goto('/platform/vms/00000000-0000-4000-8000-0000000000a1')
    await expect(page.getByTestId('vm-daily-access')).toBeVisible({ timeout: 15_000 })
    await page.getByRole('button', { name: 'More actions' }).click()
    await page.getByTestId('vm-detail-action-bar').getByRole('button', { name: 'SSH' }).click()
    await expect(page.getByTestId('vm-ssh-connect-dialog')).toBeVisible()
    await expect(page.getByTestId('vm-ssh-nat-banner')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Expose SSH & copy command' })).toBeVisible()
    const createReq = page.waitForRequest(
      (req) => req.url().includes('/port-forwards') && req.method() === 'POST',
    )
    await page.getByRole('button', { name: 'Expose SSH & copy command' }).click()
    const req = await createReq
    expect(req.postDataJSON()).toMatchObject({ host_port: 2222, vm_port: 22 })
  })

  test('Virtual Machines SSH opens NAT-aware dialog', async ({ page }) => {
    await page.goto('/platform/vms?lens=table')
    await expect(page.getByRole('heading', { name: /Virtual Machines/i })).toBeVisible({ timeout: 15_000 })
    await page.getByRole('button', { name: 'SSH' }).first().click()
    await expect(page.getByTestId('vm-ssh-connect-dialog')).toBeVisible()
    await expect(page.getByTestId('vm-ssh-nat-banner')).toBeVisible()
  })

  test('Overview SSH opens NAT-aware dialog', async ({ page }) => {
    // FleetCommandCenter isn't reachable from the bare Overview dashboard — it only ever
    // renders from Virtual Machines, which overrides testId to "machine-finder-command-center".
    // The Virtual Machines list fixture names this VM "web-01" (id v1).
    await page.goto('/platform/vms?lens=grid')
    await page.getByText('web-01').first().click({ timeout: 15_000 })
    await expect(page.getByTestId('machine-finder-command-center')).toBeVisible()
    await page.getByTestId('machine-finder-command-center').getByRole('button', { name: 'SSH' }).click()
    await expect(page.getByTestId('vm-ssh-connect-dialog')).toBeVisible()
    await expect(page.getByTestId('vm-ssh-nat-banner')).toBeVisible()
  })
})
