// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import KubevirtStorage from './KubevirtStorage'

const toast = { success: vi.fn(), error: vi.fn() }
vi.mock('../../contexts/ToastContext', () => ({ useToastContext: () => toast }))

const api = vi.hoisted(() => ({
  getKubevirtVmStorage: vi.fn(),
  postKubevirtStorageAction: vi.fn(),
  postKubevirtExportToken: vi.fn(),
}))
vi.mock('../../api/kubevirtStorage', () => api)

describe('KubevirtStorage', () => {
  it('fetches the export token only when asked and hides it again', async () => {
    api.getKubevirtVmStorage.mockResolvedValue({
      disks: [], exportError: null, memoryDump: null,
      exports: [{ name: 'web-export-1', source: 'web', phase: 'Ready', expires: null, message: '', external: [], ca: 'PEM',
        internal: [{ volume: 'root', format: 'gzip', url: 'https://virt-export-web-export-1.ns.svc/volumes/root/disk.img.gz' }] }],
    })
    api.postKubevirtExportToken.mockResolvedValue({ token: 's3cret', header: 'x-kubevirt-export-token' })
    render(<KubevirtStorage namespace="ns" name="web" />)

    const show = await screen.findByRole('button', { name: 'Show token' })
    expect(api.postKubevirtExportToken).not.toHaveBeenCalled()
    expect(screen.queryByTestId('export-token')).toBeNull()

    fireEvent.click(show)
    await waitFor(() => expect(screen.getByTestId('export-token').textContent).toBe('s3cret'))
    fireEvent.click(screen.getByRole('button', { name: 'Hide token' }))
    expect(screen.queryByTestId('export-token')).toBeNull()
  })
})
