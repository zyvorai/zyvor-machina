// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useEffect, useState } from 'react'
import { MacGlassPanel } from '../platform/mac/PlatformMacUi'
import { getAiUsage, type AiUsageSummary } from '../../api/ai'
import { formatUserError } from '../../utils/apiError'

const WINDOWS = [
  { hours: 24, label: '24 hours' },
  { hours: 168, label: '7 days' },
  { hours: 720, label: '30 days' },
]

const num = (n: number) => n.toLocaleString('en-US')
export const money = (usd: number) => (usd === 0 ? '—' : usd < 0.01 ? '<$0.01' : `$${usd.toFixed(2)}`)

/** What the AI features cost: calls, tokens, latency and spend by provider, model and purpose. Counts only, never prompts. */
export default function AiUsagePanel() {
  const [hours, setHours] = useState(24)
  const [data, setData] = useState<AiUsageSummary | null>(null)
  const [error, setError] = useState<string | null>(null)

  const load = useCallback(async () => {
    try {
      setData(await getAiUsage(hours))
      setError(null)
    } catch (e: unknown) {
      setError(formatUserError(e))
    }
  }, [hours])

  useEffect(() => {
    void load()
  }, [load])

  const t = data?.totals
  return (
    <MacGlassPanel title="Usage and cost" subtitle="Model calls made by Zyra and the AI features. Counts only; prompts and answers are not stored.">
      <div className="flex items-center gap-2 mb-3">
        <label htmlFor="ai-usage-window" className="text-xs text-[var(--text-muted)]">Window</label>
        <select id="ai-usage-window" className="input text-xs w-32" value={hours} onChange={(e) => setHours(Number(e.target.value))}>
          {WINDOWS.map((w) => <option key={w.hours} value={w.hours}>{w.label}</option>)}
        </select>
      </div>
      {error && <p role="alert" className="text-xs text-red-600">{error}</p>}
      {t && (
        <>
          <p className="text-sm text-[var(--text-primary)] mb-3">
            {num(t.calls)} calls · {num(t.failures)} failed · {num(t.prompt_tokens)} tokens in · {num(t.completion_tokens)} out · avg {Math.round(t.avg_latency_ms)} ms · {money(t.cost_usd)}
          </p>
          {data.breakdown.length === 0 ? (
            <p className="text-xs text-[var(--text-muted)]">No model calls in this window.</p>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-xs" aria-label="AI usage by model">
                <thead>
                  <tr className="text-left text-[var(--text-muted)]">
                    <th className="py-1 pr-3">Provider</th><th className="pr-3">Model</th><th className="pr-3">Purpose</th>
                    <th className="pr-3 text-right">Calls</th><th className="pr-3 text-right">Failed</th>
                    <th className="pr-3 text-right">Tokens in</th><th className="pr-3 text-right">Tokens out</th>
                    <th className="pr-3 text-right">Avg ms</th><th className="text-right">Cost</th>
                  </tr>
                </thead>
                <tbody>
                  {data.breakdown.map((r) => (
                    <tr key={`${r.provider_kind}|${r.model_id}|${r.purpose}`} className="border-t border-white/[0.06]">
                      <td className="py-1 pr-3">{r.provider_kind}</td><td className="pr-3">{r.model_id}</td><td className="pr-3">{r.purpose}</td>
                      <td className="pr-3 text-right">{num(r.calls)}</td><td className="pr-3 text-right">{num(r.failures)}</td>
                      <td className="pr-3 text-right">{num(r.prompt_tokens)}</td><td className="pr-3 text-right">{num(r.completion_tokens)}</td>
                      <td className="pr-3 text-right">{Math.round(r.avg_latency_ms)}</td><td className="text-right">{money(r.cost_usd)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          <p className="text-xs text-[var(--text-muted)] mt-2">Cost is shown only for models with a price set (PUT /api/v1/ai/providers/&#123;id&#125;/models/&#123;model&#125;/price); local models are free.</p>
        </>
      )}
    </MacGlassPanel>
  )
}
