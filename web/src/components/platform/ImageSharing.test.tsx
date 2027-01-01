// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import ImageSharing from './ImageSharing'

const api = vi.hoisted(() => ({
  listImageShares: vi.fn(), setImageVisibility: vi.fn(), shareImage: vi.fn(), unshareImage: vi.fn(),
}))
vi.mock('../../api/nativeTemplates', () => api)

const projects = vi.hoisted(() => ({ listProjectRegistry: vi.fn() }))
vi.mock('../../api/nativeProjects', () => projects)

const image = (over = {}) => ({ name: 'ubuntu', version: '24.04', visibility: 'private' as const, project: 'core', ...over })

afterEach(cleanup)
beforeEach(() => { vi.resetAllMocks(); api.listImageShares.mockResolvedValue(['lab'])
  projects.listProjectRegistry.mockResolvedValue([{ name: 'core' }, { name: 'lab' }, { name: 'ops' }])
})

it('lists the projects a private image is shared with and removes one', async () => {
  api.unshareImage.mockResolvedValue(undefined)
  render(<ImageSharing image={image()} />)
  expect(await screen.findByText('lab')).toBeTruthy()
  fireEvent.click(screen.getByRole('button', { name: 'Remove' }))
  await waitFor(() => expect(api.unshareImage).toHaveBeenCalledWith('ubuntu', '24.04', 'lab'))
})

it('shares with a typed project and hides the share list for public images', async () => {
  api.shareImage.mockResolvedValue(undefined)
  const { unmount } = render(<ImageSharing image={image()} />)
  fireEvent.change(await screen.findByLabelText('Project to share with'), { target: { value: ' ops ' } })
  fireEvent.click(screen.getByRole('button', { name: 'Share' }))
  await waitFor(() => expect(api.shareImage).toHaveBeenCalledWith('ubuntu', '24.04', 'ops'))
  unmount()
  render(<ImageSharing image={image({ visibility: 'public' })} />)
  expect(screen.queryByLabelText('Project to share with')).toBeNull()
})

it('switches visibility through the API', async () => {
  api.setImageVisibility.mockResolvedValue({})
  render(<ImageSharing image={image({ visibility: 'public' })} />)
  fireEvent.change(screen.getByLabelText('Image visibility'), { target: { value: 'private' } })
  await waitFor(() => expect(api.setImageVisibility).toHaveBeenCalledWith('ubuntu', '24.04', 'private'))
  expect(await screen.findByLabelText('Project to share with')).toBeTruthy()
})

it('suggests registry projects that could still be added', async () => {
  const { container } = render(<ImageSharing image={image()} />)
  await screen.findByText('lab')
  await waitFor(() => expect([...container.querySelectorAll('datalist option')].map((o) => o.getAttribute('value'))).toEqual(['ops']))
})

it('reports a visibility change, and nothing when the controller refuses it', async () => {
  const onChange = vi.fn()
  api.setImageVisibility.mockRejectedValueOnce(new Error('operator role required')).mockResolvedValue({})
  render(<ImageSharing image={image({ visibility: 'public', project: '' })} onVisibilityChange={onChange} />)
  const select = screen.getByLabelText('Image visibility')
  fireEvent.change(select, { target: { value: 'private' } })
  expect((await screen.findByRole('alert')).textContent).toContain('operator role required')
  expect(onChange).not.toHaveBeenCalled()
  fireEvent.change(select, { target: { value: 'private' } })
  await waitFor(() => expect(onChange).toHaveBeenCalledWith('private'))
  expect(screen.getByRole('option', { name: 'Private: only the projects below' })).toBeTruthy()
})
