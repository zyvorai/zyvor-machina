// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { test, expect, type Page } from '@playwright/test'
import { mockPlatformApi } from './platformMock'

const SECRET = 'sEcReTsEcReTsEcReTsEcReTsEcReTsEcReT1234'
const SHOTS = process.env.KEYS_SHOTS_DIR
const THEME = process.env.KEYS_THEME === 'light' ? 'light' : 'dark'

/** Screenshots at phone and desktop width; the theme is set for the whole run by KEYS_THEME. */
async function shot(page: Page, name: string) {
  if (!SHOTS) return
  for (const [size, viewport] of [['390', { width: 390, height: 844 }], ['desktop', { width: 1280, height: 900 }]] as const) {
    await page.setViewportSize(viewport)
    await page.waitForTimeout(400)
    await page.screenshot({ path: `${SHOTS}/${name}-${size}-${THEME}.png` })
  }
  await page.setViewportSize({ width: 1280, height: 720 })
}

async function mockKeys(page: Page) {
  const keys = [
    { access_key_id: 'MCAK0123456789ABCDEF', username: 'svc-console', role: 'admin', description: 'terraform on the build server', created_at: '2026-12-01 10:00:00', last_used_at: '2026-12-20 08:15:00', revoked: false },
  ]
  const bodies: string[] = []
  await page.route('**/api/v1/ec2/access-keys', async (r) => {
    if (r.request().method() === 'POST') {
      bodies.push(r.request().postData() ?? '')
      keys.unshift({ access_key_id: 'MCAKNEWNEWNEWNEW0000', username: 'svc-console', role: 'admin', description: 'ci', created_at: '2026-12-30 09:00:00', last_used_at: null as unknown as string, revoked: false })
      return r.fulfill({ json: { access_key_id: 'MCAKNEWNEWNEWNEW0000', secret_access_key: SECRET, username: 'svc-console', role: 'admin' } })
    }
    return r.fulfill({ json: keys })
  })
  await page.route('**/api/v1/ec2/access-keys/*', async (r) => {
    const id = r.request().url().split('/').pop()!
    keys.find((k) => k.access_key_id === id)!.revoked = true
    return r.fulfill({ json: { revoked: id } })
  })
  return bodies
}

async function mockSharing(page: Page) {
  const calls: string[] = []
  const shares = new Set<string>()
  const template = { id: 'tpl-1', name: 'ubuntu-golden', version: '1.0.0', source_disk: '/var/lib/libvirt/images/u.qcow2', cloud_init: true, category: 'Linux', description: 'Hardened Ubuntu image for the core team', marketplace: true, approval_status: 'approved', project: 'core', visibility: 'public' }
  await page.route('**/api/v1/templates/marketplace', (r) => r.fulfill({ json: [template] }))
  await page.route('**/api/v1/project-registry', (r) => r.fulfill({ json: [{ id: 'p1', name: 'core' }, { id: 'p2', name: 'default' }, { id: 'p3', name: 'lab' }] }))
  await page.route('**/api/v1/templates/ubuntu-golden/1.0.0/**', async (r) => {
    const req = r.request()
    const path = new URL(req.url()).pathname.split('/1.0.0/')[1]
    if (path === 'readiness') return r.fulfill({ json: { ready: true, disk_exists: true, host_online: 1, cloud_init: true, auto_fetch: false, remediation: '', source_disk: template.source_disk } })
    if (req.method() !== 'GET') calls.push(`${req.method()} ${path} ${req.postData() ?? ''}`.trim())
    if (path === 'visibility') {
      template.visibility = (req.postDataJSON() as { visibility: string }).visibility
      return r.fulfill({ json: template })
    }
    if (path === 'shares') return r.fulfill({ json: [...shares] })
    const project = path.split('/')[1]
    if (req.method() === 'PUT') shares.add(project)
    else shares.delete(project)
    return r.fulfill({ json: {} })
  })
  return calls
}

test.describe('EC2 access keys, template sharing, developer page', () => {
  test.beforeEach(async ({ page }) => {
    await mockPlatformApi(page)
    await page.addInitScript((theme) => localStorage.setItem('machina-theme', theme), THEME)
  })

  test('creates an EC2 key, shows the secret once, then revokes it', async ({ page }) => {
    const bodies = await mockKeys(page)
    const consoleText: string[] = []
    page.on('console', (m) => consoleText.push(m.text()))
    await page.goto('/platform/api-keys')
    const panel = page.getByTestId('ec2-access-keys')
    await expect(panel.getByText('MCAK0123456789ABCDEF')).toBeVisible({ timeout: 15_000 })
    await panel.getByLabel('Description (optional)').fill('ci')
    await panel.getByRole('button', { name: 'Create access key' }).click()
    await expect(panel.getByText(SECRET)).toBeVisible()
    expect(bodies).toEqual([JSON.stringify({ description: 'ci' })])
    await panel.scrollIntoViewIfNeeded()
    await shot(page, 'ec2-keys')
    const stored = await page.evaluate(() => JSON.stringify([{ ...localStorage }, { ...sessionStorage }]))
    expect(stored).not.toContain(SECRET)
    expect(consoleText.join('\n')).not.toContain(SECRET)

    await page.reload()
    await expect(panel.getByText('MCAKNEWNEWNEWNEW0000')).toBeVisible({ timeout: 15_000 })
    await expect(page.getByText(SECRET)).toHaveCount(0)

    await panel.getByRole('button', { name: 'Revoke MCAKNEWNEWNEWNEW0000' }).click()
    await page.getByRole('dialog').getByRole('button', { name: 'Revoke' }).click()
    await expect(panel.getByText('Revoked', { exact: true })).toBeVisible()
    await expect(panel.getByRole('button', { name: 'Revoke MCAKNEWNEWNEWNEW0000' })).toHaveCount(0)
  })

  test('makes a template private, shares it and warns before an impossible deploy', async ({ page }) => {
    const calls = await mockSharing(page)
    await page.goto('/platform/templates')
    const more = page.getByRole('button', { name: 'More actions for ubuntu-golden 1.0.0' })
    // The menu closes on scroll, so bring the row into view and let the scroll event pass before opening it.
    await more.scrollIntoViewIfNeeded({ timeout: 15_000 })
    await expect(async () => {
      if ((await more.getAttribute('aria-expanded')) !== 'true') await more.click()
      await page.getByRole('button', { name: 'Sharing' }).click({ timeout: 2_000 })
    }).toPass({ timeout: 20_000 })
    const sheet = page.getByRole('dialog')
    await sheet.getByLabel('Image visibility').selectOption('private')
    await sheet.getByLabel('Project to share with').fill('lab')
    await sheet.getByRole('button', { name: 'Share', exact: true }).click()
    await expect(sheet.getByRole('listitem').filter({ hasText: 'lab' })).toBeVisible()
    expect(calls).toEqual(['PUT visibility {"visibility":"private"}', 'PUT shares/lab'])
    await shot(page, 'template-sharing')
    await page.keyboard.press('Escape')
    await expect(page.getByRole('table', { name: 'Templates' }).getByText('Private')).toBeVisible()
    await shot(page, 'templates')

    await page.getByRole('button', { name: 'Deploy', exact: true }).click()
    await expect(page.getByRole('dialog').getByText(/not shared with the default project/)).toBeVisible()
    await shot(page, 'template-deploy-warning')
  })

  test('template sharing is reachable at phone width', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    await mockSharing(page)
    await page.goto('/platform/templates')
    const more = page.getByRole('button', { name: 'More actions for ubuntu-golden 1.0.0' })
    await more.scrollIntoViewIfNeeded({ timeout: 15_000 })
    await expect(async () => {
      if ((await more.getAttribute('aria-expanded')) !== 'true') await more.click()
      await page.getByRole('button', { name: 'Sharing' }).click({ timeout: 2_000 })
    }).toPass({ timeout: 20_000 })
    await expect(page.getByRole('dialog').getByLabel('Image visibility')).toBeInViewport()
  })

  test('the developer page links the controller OpenAPI and lists no route that is missing', async ({ page }) => {
    await page.route('**/api/v1/developer/overview', (r) => r.fulfill({ json: {
      summary: 'TypeScript SDK and Terraform provider for the /api/v1 API, built from this repository.',
      openapi_url: '/api/v1/openapi.json',
      sdk_typescript: { version: '0.1.0', path: 'sdk/typescript', install: 'cd sdk/typescript && npm install && npm run build', resources: ['health', 'listHosts', 'listVms'] },
      terraform: { provider_source: 'zyvor/machina', examples_path: 'terraform/provider/README.md', resources: [{}, {}, {}] },
    } }))
    await page.route('**/api/v1/developer/terraform/schema', (r) => r.fulfill({ json: [
      { name: 'machina_vm', kind: 'resource', api_path: 'POST /api/v1/vms', attributes: ['id', 'name', 'project', 'vcpus', 'memory', 'disk_size', 'storage_class', 'network', 'host_id', 'tags', 'desired_state', 'observed_state', 'guest_ip'] },
      { name: 'machina_hosts', kind: 'data', api_path: 'GET /api/v1/hosts', attributes: ['hosts', 'id', 'hostname', 'address', 'state', 'vm_count'] },
    ] }))
    await page.goto('/platform/developer')
    await expect(page.getByRole('link', { name: '/api/v1/openapi.json' })).toHaveAttribute('href', '/api/v1/platform/controller/api/v1/openapi.json', { timeout: 15_000 })
    await expect(page.getByText('zeus-security/ingest')).toHaveCount(0)
    await expect(page.getByText('POST /api/v1/metrics/ingest/remote-write')).toBeVisible()
    await shot(page, 'developer')
    await page.getByRole('table', { name: 'API resources' }).scrollIntoViewIfNeeded()
    await shot(page, 'developer-terraform')
  })
})
