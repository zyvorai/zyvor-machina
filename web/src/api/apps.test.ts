// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { beforeEach, expect, it, vi } from 'vitest'
import { applyApp, deleteApp, getApp } from './apps'

const fetch = vi.hoisted(() => vi.fn())
vi.mock('./platform', () => ({ platformFetch: fetch }))

beforeEach(() => { fetch.mockReset().mockResolvedValue({}) })

it('sends the app file as the body, not wrapped in JSON', async () => {
  await applyApp('app: web\n')
  expect(fetch).toHaveBeenCalledWith('/api/v1/apps/apply', {
    method: 'POST',
    headers: { 'Content-Type': 'application/yaml' },
    body: 'app: web\n',
  })
})

it('encodes the project and name in the path', async () => {
  await getApp('my shop?', 'web')
  await deleteApp('my shop?', 'web')
  expect(fetch).toHaveBeenNthCalledWith(1, '/api/v1/apps/my%20shop%3F/web')
  expect(fetch).toHaveBeenNthCalledWith(2, '/api/v1/apps/my%20shop%3F/web', { method: 'DELETE' })
})
