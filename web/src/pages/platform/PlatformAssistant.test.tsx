// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import PlatformAssistant from './PlatformAssistant'
import * as api from '../../api/assistant'

vi.mock('../../api/assistant')
vi.mock('../../components/platform/PlatformPageChrome', () => ({
  default: ({ children }: { children: React.ReactNode }) => <div>{children}</div>,
}))

describe('PlatformAssistant', () => {
  beforeEach(() => {
    vi.mocked(api.getAssistantStatus).mockResolvedValue({ configured: true })
    vi.mocked(api.getAssistantAdvice).mockResolvedValue({ rightsizing: [], idle: [] })
    vi.mocked(api.planChange).mockResolvedValue({ plan_id: 'p1', reply: '', steps: [{ summary: 'Shut down web (default)' }], rejected: [], expires_in_secs: 600 })
    vi.mocked(api.confirmPlan).mockResolvedValue([{ summary: 'Shut down web (default)', ok: true, task_ids: ['t'], error: null }])
  })

  it('runs a plan only after it is shown and confirmed', async () => {
    render(<MemoryRouter><PlatformAssistant /></MemoryRouter>)
    fireEvent.change(screen.getByLabelText('Change request'), { target: { value: 'stop web' } })
    const draft = screen.getByRole('button', { name: 'Draft plan' })
    await waitFor(() => expect((draft as HTMLButtonElement).disabled).toBe(false))
    fireEvent.click(draft)
    await screen.findByText('Shut down web (default)')
    expect(api.confirmPlan).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole('button', { name: 'Confirm and run' }))
    await waitFor(() => expect(api.confirmPlan).toHaveBeenCalledWith('p1'))
  })
})
