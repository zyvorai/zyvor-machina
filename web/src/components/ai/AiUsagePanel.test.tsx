// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it, vi } from 'vitest'
import { render, screen, waitFor } from '@testing-library/react'
import AiUsagePanel, { money } from './AiUsagePanel'

vi.mock('../../api/ai', () => ({
  getAiUsage: vi.fn(async () => ({
    hours: 24,
    totals: { calls: 3, failures: 1, prompt_tokens: 2000, completion_tokens: 300, avg_latency_ms: 350.4, cost_usd: 0.5 },
    breakdown: [
      { provider_kind: 'ollama', model_id: 'llama3', purpose: 'agent', calls: 3, failures: 1, prompt_tokens: 2000, completion_tokens: 300, avg_latency_ms: 350.4, cost_usd: 0.5 },
    ],
  })),
}))

describe('AiUsagePanel', () => {
  it('shows the totals and one row per provider, model and purpose', async () => {
    render(<AiUsagePanel />)
    await waitFor(() => expect(screen.getByText(/3 calls/)).toBeTruthy())
    expect(screen.getByText(/1 failed/)).toBeTruthy()
    expect(screen.getByRole('table', { name: 'AI usage by model' })).toBeTruthy()
    expect(screen.getByText('llama3')).toBeTruthy()
  })

  it('formats money without pretending a free model costs something', () => {
    expect(money(0)).toBe('—')
    expect(money(0.004)).toBe('<$0.01')
    expect(money(12.345)).toBe('$12.35')
  })
})
