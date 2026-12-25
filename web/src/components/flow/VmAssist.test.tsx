// @vitest-environment jsdom
// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import VmAssist from './VmAssist'

const api = vi.hoisted(() => ({ listUndo: vi.fn(), undoChange: vi.fn(), diagnoseVm: vi.fn() }))
vi.mock('../../api/vmAssist', () => api)
const toast = { success: vi.fn(), error: vi.fn(), info: vi.fn() }
vi.mock('../../contexts/ToastContext', () => ({ useToastContext: () => toast }))

afterEach(cleanup)

const entry = { id: 'e1', action: 'vm.disk.resize', summary: 'Grew disk vda to 40 GiB', created_at: '2026-01-01 10:00:00', used_at: null, undoable: true, discards_data: true, reason: null }

describe('VmAssist', () => {
  it('warns about lost data before undoing a snapshot-backed change', async () => {
    api.listUndo.mockResolvedValue([entry])
    api.undoChange.mockResolvedValue({ task_id: 't' })
    render(<VmAssist vmId="v1" />)
    fireEvent.click(await screen.findByRole('button', { name: 'Undo' }))
    expect(screen.getByText(/Anything written since then is lost/)).toBeTruthy()
    expect(api.undoChange).not.toHaveBeenCalled()
  })

  it('shows causes with their evidence and what was not checked', async () => {
    api.listUndo.mockResolvedValue([])
    api.diagnoseVm.mockResolvedValue({
      verdict: 'problem',
      headline: '/ is almost full',
      causes: [{ severity: 'critical', title: '/ is almost full', explanation: 'x', fix: 'Grow the disk.', evidence: ['/ 99% used'] }],
      checked: ['power state'],
      missing: ['The guest did not report its filesystems.'],
    })
    render(<VmAssist vmId="v1" />)
    fireEvent.click(screen.getByRole('button', { name: 'Check now' }))
    expect(await screen.findByText(/Seen: \/ 99% used/)).toBeTruthy()
    expect(screen.getByText(/Not checked: The guest did not report/)).toBeTruthy()
  })
})
