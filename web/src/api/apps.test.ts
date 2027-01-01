// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { beforeEach, expect, it, vi } from 'vitest'
import { appTarget, applyApp, deleteApp, getApp } from './apps'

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

it.each(['.', '..'])('refuses to send a request for project "%s", which a URL cannot hold', async (project) => {
  await expect(getApp(project, 'web')).rejects.toThrow('does not fit in a web address')
  await expect(deleteApp(project, 'web')).rejects.toThrow('does not fit in a web address')
  expect(fetch).not.toHaveBeenCalled()
})

it('reads which app a file would apply', () => {
  expect(appTarget('app: web\nimage: x\n')).toEqual({ project: 'default', name: 'web' })
  expect(appTarget('{app: web, project: shop}')).toEqual({ project: 'shop', name: 'web' })
  expect(appTarget('{"app": "web", "project": "a b"}')).toEqual({ project: 'a b', name: 'web' })
  expect(appTarget('app: "007" # comment\nproject: 1.0\n')).toEqual({ project: '1.0', name: '007' })
  expect(appTarget('app: 007\n')).toEqual({ project: 'default', name: '007' })
  expect(appTarget('env: { app: other }\napp: web\n')).toEqual({ project: 'default', name: 'web' })
  expect(appTarget('app: [unclosed')).toBeNull()
  expect(appTarget('image: x')).toBeNull()
  expect(appTarget('just text')).toBeNull()
})
