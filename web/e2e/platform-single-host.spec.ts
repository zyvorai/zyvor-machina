// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { test, expect } from '@playwright/test'
import { mockPlatformApi } from './platformMock'

// A daemon-only install: the dashboard and machine list show this host, not an empty fleet.
test.beforeEach(async ({ page }) => {
  await mockPlatformApi(page, { tier: 'normal' })
  await page.route('**/platform/controller/**', (route) =>
    route.fulfill({ status: 503, contentType: 'application/json', body: JSON.stringify({ error: 'no controller', error_code: 'platform_controller_not_configured' }) }),
  )
  await page.route(/\/api\/v1\/vms(\?|$)/, (route) =>
    route.fulfill({ json: [
      { name: 'web-01', state: 'running', vcpus: 2, memory_mb: 4096, guest_ip: '192.168.122.50' },
      { name: 'db-01', state: 'shutoff', vcpus: 4, memory_mb: 8192 },
    ] }),
  )
  await page.route(/\/api\/v1\/node$/, (route) => route.fulfill({ json: { hostname: 'host-1', cpu_threads: 12 } }))
  await page.route(/\/api\/v1\/host\/stats$/, (route) =>
    route.fulfill({ json: { cpu_percent: 38, memory_percent: 61, memory_used_mb: 19968, memory_total_mb: 32768, disk_percent: 68, disk_used_gb: 588, disk_total_gb: 915 } }),
  )
})

test('single-host dashboard shows capacity and machines', async ({ page }) => {
  await page.goto('/platform')
  const dash = page.getByTestId('host-dashboard')
  await expect(dash.getByRole('heading', { level: 1, name: '1 of 2 running.' })).toBeVisible({ timeout: 15_000 })
  await expect(dash.getByRole('img', { name: 'CPU 38 percent' })).toBeVisible()
  await expect(dash.getByRole('link', { name: /web-01/ })).toBeVisible()
})

test('single-host machine list filters and opens a machine', async ({ page }) => {
  await page.goto('/platform/vms')
  const list = page.getByTestId('host-vm-list')
  await expect(list.getByRole('link', { name: /db-01/ })).toBeVisible({ timeout: 15_000 })
  await list.getByRole('button', { name: 'Running' }).click()
  await expect(list.getByRole('link', { name: /db-01/ })).toHaveCount(0)
  await list.getByRole('link', { name: /web-01/ }).click()
  await expect(page).toHaveURL(/\/vms\/web-01/)
})
