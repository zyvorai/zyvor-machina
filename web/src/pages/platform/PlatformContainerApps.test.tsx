// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { MemoryRouter, Route, Routes } from 'react-router'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { ContainerApp } from '../../api/apps'
import PlatformContainerApps from './PlatformContainerApps'
import PlatformContainerAppDetail from './PlatformContainerAppDetail'

const api = vi.hoisted(() => ({ listApps: vi.fn(), getApp: vi.fn(), applyApp: vi.fn(), deleteApp: vi.fn() }))
const missing = Object.assign(new Error('not found'), { error_code: 'not_found' })
const toast = vi.hoisted(() => ({ success: vi.fn(), error: vi.fn() }))
vi.mock('../../api/apps', async (actual) => ({ ...await actual<typeof import('../../api/apps')>(), ...api }))
vi.mock('../../contexts/ToastContext', () => ({ useToastContext: () => toast }))

const copy = (id: string, host: string, state: string, error = '') => ({ id, host, image: 'nginx:alpine', state, attempts: 0, error })
const web: ContainerApp = {
  project: 'shop', name: 'web', image: 'nginx:alpine', replicas: 3, running: 2, generation: 1,
  status: 'waiting: no answering host has 0.5 CPU and 256Mi memory free',
  copies: [copy('1', 'node-a', 'running'), copy('2', 'node-a', 'running')],
}

const show = (path = '/platform/apps') => render(
  <MemoryRouter initialEntries={[path]}>
    <Routes>
      <Route path="/platform/apps" element={<PlatformContainerApps />} />
      <Route path="/platform/apps/:project/:name" element={<PlatformContainerAppDetail />} />
    </Routes>
  </MemoryRouter>,
)

afterEach(cleanup)
beforeEach(() => {
  vi.resetAllMocks()
  api.listApps.mockResolvedValue([web])
  api.getApp.mockResolvedValue(web)
  api.deleteApp.mockResolvedValue({ deleted: true })
})

it('lists wanted against running copies, placement and why it is waiting', async () => {
  show()
  expect(await screen.findByText('2 / 3 running')).toBeTruthy()
  expect(screen.getByText('node-a ×2')).toBeTruthy()
  expect(screen.getByText(web.status)).toBeTruthy()
  expect(screen.getByRole('note').textContent).toContain('Experimental')
})

it('says there are no apps only after a list has arrived', async () => {
  api.listApps.mockResolvedValue([])
  show()
  expect(await screen.findByText('No apps to show')).toBeTruthy()
})

it('shows a failed first load as an error, not as an empty list', async () => {
  api.listApps.mockRejectedValue(new Error('controller down'))
  show()
  expect((await screen.findByRole('alert')).textContent).toContain('controller down')
  expect(screen.queryByText('No apps to show')).toBeNull()
})

it('deletes only after confirmation', async () => {
  show()
  fireEvent.click(await screen.findByRole('button', { name: 'Delete shop/web' }))
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Cancel' }))
  expect(api.deleteApp).not.toHaveBeenCalled()
  fireEvent.click(screen.getByRole('button', { name: 'Delete shop/web' }))
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Delete' }))
  await waitFor(() => expect(api.deleteApp).toHaveBeenCalledWith('shop', 'web'))
})

it('keeps the file and shows the reason when apply is refused', async () => {
  api.getApp.mockRejectedValue(missing)
  api.applyApp.mockRejectedValue(new Error('replicas: at most 50'))
  show()
  fireEvent.click(await screen.findByRole('button', { name: /Apply app file/ }))
  const file = screen.getByLabelText('App file') as HTMLTextAreaElement
  fireEvent.change(file, { target: { value: 'app: x\nreplicas: 99\n' } })
  fireEvent.click(screen.getByRole('button', { name: 'Apply' }))
  expect((await screen.findByRole('alert')).textContent).toContain('replicas: at most 50')
  expect(api.applyApp).toHaveBeenCalledWith('app: x\nreplicas: 99\n')
  expect(file.value).toBe('app: x\nreplicas: 99\n')
})

it('closes the form and reloads after a successful apply', async () => {
  api.getApp.mockRejectedValue(missing)
  api.applyApp.mockResolvedValue({ project: 'default', name: 'web', replicas: 2, generation: 1 })
  show()
  fireEvent.click(await screen.findByRole('button', { name: /Apply app file/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Apply' }))
  await waitFor(() => expect(screen.queryByLabelText('App file')).toBeNull())
  expect(api.listApps).toHaveBeenCalledTimes(2)
})

it('shows each copy on the detail page and returns to the list after deleting', async () => {
  api.getApp.mockResolvedValue({ ...web, running: 0, copies: [copy('1', '', 'failed', 'image not found')] })
  show('/platform/apps/shop/web')
  expect(await screen.findByText('image not found')).toBeTruthy()
  expect(screen.getByText('unknown host')).toBeTruthy()
  expect(api.getApp).toHaveBeenCalledWith('shop', 'web')
  fireEvent.click(screen.getByRole('button', { name: /Delete/ }))
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Delete' }))
  await waitFor(() => expect(api.listApps).toHaveBeenCalled())
})

it('keeps the last answer on screen when a refresh fails', async () => {
  show('/platform/apps/shop/web')
  await screen.findByText('2 / 3 running')
  api.getApp.mockRejectedValue(new Error('gone away'))
  fireEvent.click(screen.getByRole('button', { name: 'Refresh' }))
  expect((await screen.findByRole('alert')).textContent).toContain('gone away')
  expect(screen.getByText('2 / 3 running')).toBeTruthy()
})
