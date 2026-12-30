// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter, Route, Routes } from 'react-router'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { ContainerApp } from '../../api/apps'
import PlatformContainerApps from './PlatformContainerApps'
import PlatformContainerAppDetail from './PlatformContainerAppDetail'

const api = vi.hoisted(() => ({ listApps: vi.fn(), getApp: vi.fn(), applyApp: vi.fn(), deleteApp: vi.fn() }))
const toast = vi.hoisted(() => ({ success: vi.fn(), error: vi.fn() }))
vi.mock('../../api/apps', async (actual) => ({ ...await actual<typeof import('../../api/apps')>(), ...api }))
vi.mock('../../contexts/ToastContext', () => ({ useToastContext: () => toast }))

const web: ContainerApp = {
  project: 'shop', name: 'web', image: 'nginx:alpine', replicas: 3, running: 2, generation: 1, status: '',
  copies: [{ id: '1', host: 'node-a', image: 'nginx:alpine', state: 'running', attempts: 0, error: '' }],
}
const missing = Object.assign(new Error('not found'), { error_code: 'not_found' })
const applied = { project: 'default', name: 'web', replicas: 2, generation: 1 }
const never = () => new Promise<never>(() => {})
const later = <T,>(ms: number, v: T) => new Promise<T>((r) => setTimeout(() => r(v), ms))
const tick = (ms = 0) => act(async () => { await vi.advanceTimersByTimeAsync(ms) })

const show = (path = '/platform/apps') => render(
  <MemoryRouter initialEntries={[path]}>
    <Routes>
      <Route path="/platform/apps" element={<PlatformContainerApps />} />
      <Route path="/platform/apps/:project/:name" element={<PlatformContainerAppDetail />} />
    </Routes>
  </MemoryRouter>,
)
const openForm = () => fireEvent.click(screen.getByRole('button', { name: /Apply app file/ }))
const submit = () => fireEvent.submit(screen.getByLabelText('App file').closest('form')!)

beforeEach(() => {
  vi.useFakeTimers()
  vi.resetAllMocks()
  api.listApps.mockResolvedValue([web])
  api.getApp.mockResolvedValue(web)
  api.deleteApp.mockResolvedValue({ deleted: true })
  api.applyApp.mockResolvedValue(applied)
})
afterEach(() => { cleanup(); vi.useRealTimers() })

describe('loading and polling', () => {
  it('shows neither an empty state nor a table while the first load is pending', async () => {
    api.listApps.mockImplementation(never)
    show(); await tick(5000)
    expect(screen.queryByText('No apps to show')).toBeNull()
    expect(screen.queryByRole('table')).toBeNull()
  })

  it('polls every 10 s and stops after unmount', async () => {
    const view = show(); await tick()
    await tick(30_000)
    expect(api.listApps).toHaveBeenCalledTimes(4)
    view.unmount(); await tick(30_000)
    expect(api.listApps).toHaveBeenCalledTimes(4)
  })

  it('recovers when a later poll succeeds', async () => {
    api.listApps.mockRejectedValueOnce(new Error('boom'))
    show(); await tick()
    expect(screen.getByRole('alert').textContent).toContain('boom')
    await tick(10_000)
    expect(screen.queryByRole('alert')).toBeNull()
    expect(screen.getByText('web')).toBeTruthy()
  })

  it('stops polling when the host has no controller', async () => {
    api.listApps.mockRejectedValue(Object.assign(new Error('none'), { error_code: 'platform_controller_not_configured' }))
    show(); await tick(60_000)
    expect(api.listApps).toHaveBeenCalledTimes(1)
  })

  it('shows the list when each answer takes longer than the poll interval', async () => {
    api.listApps.mockImplementation(() => later(12_000, [web]))
    show(); await tick(60_000)
    expect(screen.queryByText('web')).toBeTruthy()
  })

  it('does not stack requests while one is still pending', async () => {
    api.listApps.mockImplementation(never)
    show(); await tick(60_000)
    expect(api.listApps).toHaveBeenCalledTimes(1)
  })
})

describe('polling after a slow answer', () => {
  it('goes back to polling once the pending request settles', async () => {
    api.listApps.mockImplementationOnce(() => later(25_000, [web]))
    show(); await tick(25_000)
    expect(api.listApps).toHaveBeenCalledTimes(1)
    await tick(10_000)
    expect(api.listApps).toHaveBeenCalledTimes(2)
  })
})

describe('apply', () => {
  const button = (name: string) => fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name }))
  const start = async () => { show(); await tick(); openForm() }

  beforeEach(() => { api.getApp.mockRejectedValue(missing) })

  it('applies a new app without asking', async () => {
    await start(); submit(); await tick()
    expect(api.getApp).toHaveBeenCalledWith('default', 'web')
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(api.applyApp).toHaveBeenCalledTimes(1)
  })

  it('asks before replacing an existing app', async () => {
    api.getApp.mockResolvedValue(web)
    await start(); submit(); await tick()
    expect(screen.getByRole('dialog').textContent).toContain('already exists in project "shop"')
    expect(api.applyApp).not.toHaveBeenCalled()
    button('Cancel')
    expect(api.applyApp).not.toHaveBeenCalled()
    expect(screen.getByLabelText('App file')).toBeTruthy()
    submit(); await tick(); button('Replace'); await tick()
    expect(api.applyApp).toHaveBeenCalledTimes(1)
    expect(screen.queryByLabelText('App file')).toBeNull()
  })

  it('does not apply when it cannot tell whether the app exists', async () => {
    api.getApp.mockRejectedValue(new Error('database is locked'))
    await start(); submit(); await tick()
    expect(screen.getByRole('alert').textContent).toContain('database is locked')
    expect(api.applyApp).not.toHaveBeenCalled()
  })

  it('does not apply if the form is cancelled while checking', async () => {
    api.getApp.mockImplementation(() => later(1000, web))
    await start(); submit()
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    await tick(1000)
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(api.applyApp).not.toHaveBeenCalled()
  })

  it('refuses a project a web address cannot hold', async () => {
    await start()
    fireEvent.change(screen.getByLabelText('App file'), { target: { value: 'app: web\nproject: ".."\n' } })
    submit(); await tick()
    expect(screen.getByRole('alert').textContent).toContain('cannot be called')
    expect(api.applyApp).not.toHaveBeenCalled()
  })

  it('leaves a file it cannot read to the controller', async () => {
    await start()
    fireEvent.change(screen.getByLabelText('App file'), { target: { value: 'app: [unclosed' } })
    submit(); await tick()
    expect(api.getApp).not.toHaveBeenCalled()
    expect(api.applyApp).toHaveBeenCalledWith('app: [unclosed')
  })

  it('sends once on a double submit', async () => {
    api.applyApp.mockImplementation(never)
    await start(); submit(); submit(); await tick()
    submit(); await tick()
    expect(api.applyApp).toHaveBeenCalledTimes(1)
  })

  it('does not send a blank file', async () => {
    await start()
    fireEvent.change(screen.getByLabelText('App file'), { target: { value: '  \n ' } })
    submit(); await tick()
    expect(api.applyApp).not.toHaveBeenCalled()
  })

  it('forgets the previous error after Cancel and reopen', async () => {
    api.applyApp.mockRejectedValue(new Error('replicas: at most 50'))
    await start(); submit(); await tick()
    expect(screen.getByText('replicas: at most 50')).toBeTruthy()
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    openForm()
    expect(screen.queryByText('replicas: at most 50')).toBeNull()
  })

  it('reports a refusal that arrives after the form was closed', async () => {
    api.applyApp.mockImplementation(() => new Promise((_, no) => setTimeout(() => no(new Error('refused')), 1000)))
    await start(); submit(); await tick()
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    await tick(1000)
    expect(toast.error).toHaveBeenCalledWith('refused')
    openForm()
    expect(screen.queryByRole('alert')).toBeNull()
  })
})

describe('delete', () => {
  const confirm = () => fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Delete' }))

  it('Escape closes the dialog without deleting', async () => {
    show(); await tick()
    fireEvent.click(screen.getByRole('button', { name: 'Delete shop/web' }))
    fireEvent.keyDown(document, { key: 'Escape' })
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(api.deleteApp).not.toHaveBeenCalled()
  })

  it('reports a refused delete and keeps the row', async () => {
    api.deleteApp.mockRejectedValue(new Error('needs operator'))
    show(); await tick()
    fireEvent.click(screen.getByRole('button', { name: 'Delete shop/web' })); confirm(); await tick()
    expect(toast.error).toHaveBeenCalledWith('needs operator')
    expect(screen.getByText('web')).toBeTruthy()
  })

  it('cannot send a second delete while the first is pending', async () => {
    api.deleteApp.mockImplementation(never)
    show(); await tick()
    fireEvent.click(screen.getByRole('button', { name: 'Delete shop/web' })); confirm()
    const again = screen.getByRole('button', { name: 'Delete shop/web' }) as HTMLButtonElement
    fireEvent.click(again)
    if (screen.queryByRole('dialog')) confirm()
    expect(api.deleteApp).toHaveBeenCalledTimes(1)
  })

  it('detail: disables Delete while pending', async () => {
    api.deleteApp.mockImplementation(never)
    show('/platform/apps/shop/web'); await tick()
    fireEvent.click(screen.getByRole('button', { name: /Delete/ })); confirm()
    expect((screen.getByRole('button', { name: /Deleting/ }) as HTMLButtonElement).disabled).toBe(true)
  })
})

describe('a project called ".."', () => {
  it('is listed without a link and cannot be deleted', async () => {
    api.listApps.mockResolvedValue([{ ...web, project: '..' }])
    show(); await tick()
    expect(screen.queryByRole('link', { name: 'web' })).toBeNull()
    expect((screen.getByRole('button', { name: 'Delete ../web' }) as HTMLButtonElement).disabled).toBe(true)
    expect(screen.getByText(/cannot be opened or deleted here/)).toBeTruthy()
  })
})

describe('detail', () => {
  it('explains zero wanted copies', async () => {
    api.getApp.mockResolvedValue({ ...web, replicas: 0, running: 0, copies: [] })
    show('/platform/apps/shop/web'); await tick()
    expect(screen.getByText('This app asks for zero copies.')).toBeTruthy()
  })

  it('decodes odd project names from the address', async () => {
    const project = 'a b%20?#&é'
    show(`/platform/apps/${encodeURIComponent(project)}/web`); await tick()
    expect(api.getApp).toHaveBeenCalledWith(project, 'web')
  })
})
