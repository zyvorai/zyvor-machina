// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import Ec2AccessKeys from './Ec2AccessKeys'

const api = vi.hoisted(() => ({
  listEc2AccessKeys: vi.fn(), createEc2AccessKey: vi.fn(), revokeEc2AccessKey: vi.fn(),
}))
vi.mock('../../api/ec2Keys', () => api)

const toast = vi.hoisted(() => ({ success: vi.fn(), error: vi.fn(), info: vi.fn(), warning: vi.fn() }))
vi.mock('../../contexts/ToastContext', () => ({ useToastContext: () => toast }))

const key = (over = {}) => ({
  access_key_id: 'MCAKAAAA', username: 'svc', role: 'admin', description: 'ci',
  created_at: '2026-12-01 10:00:00', last_used_at: null, revoked: false, ...over,
})
const SECRET = 'sEcReTsEcReTsEcReTsEcReTsEcReTsEcReT1234'

afterEach(cleanup)
beforeEach(() => {
  vi.resetAllMocks()
  api.listEc2AccessKeys.mockResolvedValue([key(), key({ access_key_id: 'MCAKOLD', revoked: true })])
})

it('lists keys and offers revoke only for live ones', async () => {
  render(<Ec2AccessKeys />)
  expect(await screen.findByText('MCAKAAAA')).toBeTruthy()
  expect(screen.getByText('Revoked')).toBeTruthy()
  expect(screen.getByRole('button', { name: 'Revoke MCAKAAAA' })).toBeTruthy()
  expect(screen.queryByRole('button', { name: 'Revoke MCAKOLD' })).toBeNull()
})

it('shows a new secret once, without storing, logging or toasting it', async () => {
  api.createEc2AccessKey.mockResolvedValue({ access_key_id: 'MCAKNEW', secret_access_key: SECRET, username: 'svc', role: 'admin' })
  const logs = ['log', 'info', 'warn', 'error', 'debug'].map((m) => vi.spyOn(console, m as 'log').mockImplementation(() => {}))
  const store = vi.spyOn(Storage.prototype, 'setItem')
  render(<Ec2AccessKeys />)
  fireEvent.change(await screen.findByLabelText('Description (optional)'), { target: { value: '  build box  ' } })
  fireEvent.click(screen.getByRole('button', { name: 'Create access key' }))
  expect(await screen.findByText(SECRET)).toBeTruthy()
  expect(api.createEc2AccessKey).toHaveBeenCalledWith('build box')
  const everything = JSON.stringify([...logs.map((l) => l.mock.calls), store.mock.calls, toast.success.mock.calls, toast.error.mock.calls])
  expect(everything).not.toContain(SECRET)
  fireEvent.click(screen.getByRole('button', { name: 'I have saved it' }))
  expect(screen.queryByText(SECRET)).toBeNull()
  logs.forEach((l) => l.mockRestore())
  store.mockRestore()
})

it('revokes only after confirmation', async () => {
  api.revokeEc2AccessKey.mockResolvedValue({ revoked: 'MCAKAAAA' })
  render(<Ec2AccessKeys />)
  fireEvent.click(await screen.findByRole('button', { name: 'Revoke MCAKAAAA' }))
  expect(api.revokeEc2AccessKey).not.toHaveBeenCalled()
  const dialog = screen.getByRole('dialog')
  fireEvent.click(within(dialog).getByRole('button', { name: 'Revoke' }))
  await waitFor(() => expect(api.revokeEc2AccessKey).toHaveBeenCalledWith('MCAKAAAA'))
})

it('says why the list cannot be read and offers no create form', async () => {
  api.listEc2AccessKeys.mockRejectedValue(new Error('admin role required'))
  render(<Ec2AccessKeys />)
  expect((await screen.findByRole('alert')).textContent).toContain('admin role required')
  expect(screen.queryByRole('button', { name: 'Create access key' })).toBeNull()
})
