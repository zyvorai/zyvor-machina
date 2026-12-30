// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// Container Apps pages against a mocked controller. Set APPS_SHOTS=<dir> to keep screenshots.

import { test, expect, type Page, type Route } from '@playwright/test'
import { mockPlatformApi } from './platformMock'

const APPS = /\/platform\/controller\/api\/v1\/apps(\/.*)?$/
const shots = process.env.APPS_SHOTS

const copy = (i: number, over: Record<string, unknown> = {}) => ({
  id: `c${i}`, host: `node-${i % 3}`, image: 'docker.io/library/nginx:alpine', state: 'running', attempts: 0, error: '', ...over,
})
const web = {
  project: 'shop', name: 'web', image: 'docker.io/library/nginx:alpine', replicas: 3, running: 2, generation: 2,
  status: 'starting: 2 of 3 copies running; last error: netavark: create veth pair: Invalid argument',
  copies: [copy(1), copy(2), copy(3, { state: 'failed', attempts: 2, error: 'netavark: create veth pair: Invalid argument' })],
}
const longName = 'a'.repeat(40)
const longProject = 'project'.repeat(9) + 'x'
const longImage = `registry.example.com/${'verylongpathsegment'.repeat(20)}:latest`
const long = {
  project: longProject, name: longName, image: longImage, replicas: 50, running: 0, generation: 1,
  status: `starting: 0 of 50 copies running; last error: ${'E'.repeat(200)}`,
  copies: Array.from({ length: 50 }, (_, i) => copy(i, {
    host: `${'very-long-hostname-'.repeat(3)}${i % 7}`, image: longImage,
    state: i === 0 ? 'configured-and-waiting-for-a-very-long-engine-state-name' : 'pending',
    error: i < 2 ? `pull_${'z'.repeat(300)}` : '',
  })),
}

type Handler = (route: Route) => unknown
async function open(page: Page, handler: Handler, path = '/platform/apps', theme = 'dark') {
  await page.addInitScript((t) => localStorage.setItem('machina-theme', t), theme)
  await mockPlatformApi(page)
  await page.route(APPS, handler as (r: Route) => Promise<void>)
  await page.goto(path)
}
const notFound = { status: 404, json: { error: 'not found', error_code: 'not_found' } }
const serve = (list: unknown[]): Handler => (route) => {
  const url = new URL(route.request().url())
  if (url.pathname.endsWith('/apps')) return route.fulfill({ json: list })
  const found = (list as { project: string; name: string }[]).find(
    (a) => url.pathname.endsWith(`/apps/${encodeURIComponent(a.project)}/${a.name}`),
  )
  return route.fulfill(found ? { json: found } : notFound)
}
/** Nothing on the page, in a table or in a dialog scrolls sideways. */
const expectFits = async (page: Page) => {
  const o = await overflow(page)
  expect([o.doc, o.page, o.dialog, ...o.tables].filter((px) => px > 1)).toEqual([])
}
const shot = async (page: Page, name: string) => {
  if (!shots) return
  await page.waitForTimeout(500)
  await page.screenshot({ path: `${shots}/${name}.png`, fullPage: true })
}
/** Pixels by which anything scrolls sideways: the document and the apps page itself. */
const overflow = (page: Page) => page.evaluate(() => {
  const el = document.querySelector('.apple-page') as HTMLElement | null
  const dialog = document.querySelector('[role="dialog"]') as HTMLElement | null
  const w = (e: HTMLElement | null) => (e ? e.scrollWidth - e.clientWidth : 0)
  return {
    doc: w(document.documentElement), page: w(el), dialog: w(dialog),
    tables: [...document.querySelectorAll('table')].map((t) => w(t.parentElement)),
  }
})

for (const theme of ['dark', 'light']) {
  for (const [size, viewport] of [['wide', { width: 1280, height: 800 }], ['phone', { width: 390, height: 844 }]] as const) {
    test.describe(`${theme} ${size}`, () => {
      test.use({ viewport })
      const tag = `${theme}-${size}`

      test('list, apply form, confirm dialog', async ({ page }) => {
        await open(page, serve([web, { ...web, name: 'idle', replicas: 0, running: 0, status: '', copies: [] }]), undefined, theme)
        await expect(page.getByText('2 / 3 running')).toBeVisible()
        await shot(page, `${tag}-list`)
        await expectFits(page)
        await page.getByRole('button', { name: /Apply app file/ }).click()
        await shot(page, `${tag}-form`)
        await page.getByRole('button', { name: 'Delete shop/web' }).click()
        await expect(page.getByRole('dialog')).toBeVisible()
        await shot(page, `${tag}-dialog`)
      })

      test('empty', async ({ page }) => {
        await open(page, serve([]), undefined, theme)
        await expect(page.getByText('No apps to show')).toBeVisible()
        await shot(page, `${tag}-empty`)
      })

      test('loading', async ({ page }) => {
        await open(page, () => {}, undefined, theme)
        await page.waitForTimeout(1500)
        await expect(page.getByText('No apps to show')).toHaveCount(0)
        await shot(page, `${tag}-loading`)
      })

      for (const [status, body] of [
        [401, { error: 'invalid or expired token', error_code: 'unauthorized' }],
        [403, { error: 'you are not a member of this project', error_code: 'forbidden' }],
        [500, { error: 'database is locked', error_code: 'internal_error' }],
      ] as const) {
        test(`error ${status}`, async ({ page }) => {
          await open(page, (r) => r.fulfill({ status, json: body }), undefined, theme)
          const alert = page.getByRole('alert').filter({ hasText: 'Apps unavailable' })
          await expect(alert).toContainText(body.error)
          await expect(page.getByText('No apps to show')).toHaveCount(0)
          await expect(page).toHaveURL(/\/platform\/apps$/)
          console.log(tag, status, (await alert.innerText()).replace(/\n/g, ' | '))
          await shot(page, `${tag}-${status}`)
        })
      }

      test('very long strings', async ({ page }) => {
        await open(page, serve([long]), undefined, theme)
        await expect(page.getByText('0 / 50 running')).toBeVisible()
        await expectFits(page)
        await shot(page, `${tag}-long-list`)
        await page.getByRole('button', { name: `Delete ${longProject}/${longName}` }).click()
        await expect(page.getByRole('dialog')).toBeVisible()
        await expectFits(page)
        await shot(page, `${tag}-long-dialog`)
        await page.keyboard.press('Escape')
        await page.getByRole('link', { name: longName }).click()
        await expect(page.getByRole('table')).toBeVisible()
        await expect(page.locator('tbody tr')).toHaveCount(50)
        await expectFits(page)
        await shot(page, `${tag}-long-detail`)
      })

      test('detail', async ({ page }) => {
        await open(page, serve([web]), '/platform/apps/shop/web', theme)
        await expect(page.getByText('2 / 3 running')).toBeVisible()
        await expectFits(page)
        await shot(page, `${tag}-detail`)
      })
    })
  }
}

test('apply sends the raw file, shows an invalid-YAML refusal and sends once on double click', async ({ page }) => {
  const posts: { type: string; body: string }[] = []
  await open(page, async (route) => {
    const req = route.request()
    if (req.method() !== 'POST') {
      return route.fulfill(req.url().endsWith('/apps') ? { json: [] } : notFound)
    }
    posts.push({ type: req.headers()['content-type'], body: req.postData() ?? '' })
    await new Promise((r) => setTimeout(r, 700))
    return route.fulfill({ status: 400, json: { error: 'resources: missing field `memory` at line 3 column 12', error_code: 'invalid_request' } })
  })
  await page.getByRole('button', { name: /Apply app file/ }).click()
  await page.getByLabel('App file').fill('app: [unclosed\n  <b>: x\n')
  await page.getByRole('button', { name: 'Apply', exact: true }).dblclick()
  await expect(page.getByRole('alert')).toContainText('missing field')
  expect(posts).toEqual([{ type: 'application/yaml', body: 'app: [unclosed\n  <b>: x\n' }])
  await shot(page, 'invalid-yaml')
})

test('delete from the list: confirm first, and only one request while it is pending', async ({ page }) => {
  const deletes: string[] = []
  await open(page, async (route) => {
    const req = route.request()
    if (req.method() !== 'DELETE') return route.fulfill({ json: [web] })
    deletes.push(new URL(req.url()).pathname)
    await new Promise((r) => setTimeout(r, 1500))
    return route.fulfill({ json: { deleted: true } })
  })
  const row = page.getByRole('button', { name: 'Delete shop/web' })
  await row.click(); await page.getByRole('dialog').getByRole('button', { name: 'Cancel' }).click()
  expect(deletes).toHaveLength(0)
  await row.click(); await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).dblclick()
  await expect(row).toBeDisabled()
  await expect(row).toContainText('Deleting')
  await expect(row).toBeEnabled()
  expect(deletes).toEqual(['/api/v1/platform/controller/api/v1/apps/shop/web'])
})

for (const theme of ['dark', 'light']) {
  for (const [size, viewport] of [['wide', { width: 1280, height: 800 }], ['phone', { width: 390, height: 844 }]] as const) {
    test(`replacing an existing app asks first (${theme} ${size})`, async ({ page }) => {
      await page.setViewportSize(viewport)
      let posts = 0
      const existing = { ...web, project: 'default' }
      await open(page, (route) => {
        if (route.request().method() !== 'POST') return serve([existing])(route)
        posts += 1
        return route.fulfill({ json: { project: 'default', name: 'web', replicas: 2, generation: 3 } })
      }, undefined, theme)
      await page.getByRole('button', { name: /Apply app file/ }).click()
      await page.getByRole('button', { name: 'Apply', exact: true }).click()
      const dialog = page.getByRole('dialog')
      await expect(dialog).toContainText('already exists in project "default"')
      expect(posts).toBe(0)
      await shot(page, `${theme}-${size}-replace`)
      await dialog.getByRole('button', { name: 'Replace' }).click()
      await expect(page.getByLabel('App file')).toHaveCount(0)
      expect(posts).toBe(1)
    })
  }
}

test('shows the list from a controller slower than the poll interval', async ({ page }) => {
  let calls = 0
  await open(page, async (route) => {
    calls += 1
    await new Promise((r) => setTimeout(r, 11_000))
    await route.fulfill({ json: [web] }).catch(() => {})
  })
  await expect(page.getByText('2 / 3 running')).toBeVisible({ timeout: 20_000 })
  expect(calls).toBe(1)
})

test('an app in a project called ".." is not linked or deletable', async ({ page }) => {
  await open(page, serve([{ ...web, project: '..' }]))
  await expect(page.getByRole('button', { name: 'Delete ../web' })).toBeDisabled()
  await expect(page.getByRole('link', { name: 'web', exact: true })).toHaveCount(0)
  await shot(page, 'dot-project')
})
