// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useCallback, useEffect, useState } from 'react'
import { Link } from 'react-router'
import { MacGlassPanel } from '../../components/platform/mac/PlatformMacUi'
import PlatformPageChrome from '../../components/platform/PlatformPageChrome'
import {
  askAssistant,
  confirmPlan,
  getAssistantAdvice,
  getAssistantStatus,
  planChange,
  type AssistantAdvice,
  type AssistantPlan,
  type AssistantStepResult,
} from '../../api/assistant'
import { formatUserError } from '../../utils/apiError'
import { hubLinkClasses } from '../../utils/semanticColors'

export default function PlatformAssistant() {
  const [configured, setConfigured] = useState<boolean | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [question, setQuestion] = useState('')
  const [answer, setAnswer] = useState('')
  const [request, setRequest] = useState('')
  const [plan, setPlan] = useState<AssistantPlan | null>(null)
  const [results, setResults] = useState<AssistantStepResult[] | null>(null)
  const [advice, setAdvice] = useState<AssistantAdvice | null>(null)
  const [busy, setBusy] = useState(false)

  const run = useCallback(async (work: () => Promise<void>) => {
    setBusy(true)
    setError(null)
    try {
      await work()
    } catch (e: unknown) {
      setError(formatUserError(e))
    } finally {
      setBusy(false)
    }
  }, [])

  useEffect(() => {
    void run(async () => {
      setConfigured((await getAssistantStatus()).configured)
      setAdvice(await getAssistantAdvice())
    })
  }, [run])

  const off = configured !== true
  const noAdvice = advice && advice.rightsizing.length === 0 && advice.idle.length === 0

  return (
    <PlatformPageChrome title="Assistant" subtitle="Ask about your machines, or describe a change and confirm it">
      {error && <p role="alert" className="text-sm text-[#ff453a]">{error}</p>}
      {configured === false && (
        <p className="text-sm text-[var(--text-muted)]">
          AI is off. An administrator can <Link className={hubLinkClasses()} to="/platform/ai-providers">add a provider</Link> and
          enable AI in platform settings. Sizing advice below works without it.
        </p>
      )}

      <MacGlassPanel title="Ask" subtitle="Read-only. Answers cover the machines and hosts you can see.">
        <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); void run(async () => { setAnswer(''); const r = await askAssistant(question); setAnswer(r.truncated ? `${r.answer}\n\n(Only ${r.vms_considered} machines were considered.)` : r.answer) }) }}>
          <input className="input flex-1" aria-label="Question" placeholder="Which machines on the busiest host are stopped?" maxLength={2000} value={question} onChange={(e) => setQuestion(e.target.value)} />
          <button type="submit" className="btn-primary" disabled={busy || off || !question.trim()}>Ask</button>
        </form>
        {answer && <p className="text-sm mt-3 whitespace-pre-wrap">{answer}</p>}
      </MacGlassPanel>

      <MacGlassPanel title="Do" subtitle="Create, start, stop or resize. Nothing runs until you confirm the plan.">
        <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); void run(async () => { setPlan(null); setResults(null); setPlan(await planChange(request)) }) }}>
          <input className="input flex-1" aria-label="Change request" placeholder="Resize web-1 to 4 vCPUs and 8 GiB" maxLength={2000} value={request} onChange={(e) => { setRequest(e.target.value); setPlan(null) }} />
          <button type="submit" className="btn-secondary" disabled={busy || off || !request.trim()}>Draft plan</button>
        </form>
        {plan && (
          <div className="mt-3 space-y-2" data-testid="assistant-plan">
            {plan.reply && <p className="text-sm text-[var(--text-muted)]">{plan.reply}</p>}
            <ol className="list-decimal pl-5 text-sm">{plan.steps.map((s, i) => <li key={i}>{s.summary}</li>)}</ol>
            {plan.rejected.map((r, i) => <p key={i} className="text-xs text-[#ff9f0a]">Not included: {r}</p>)}
            {plan.plan_id && (
              <div className="flex gap-2">
                <button type="button" className="btn-primary" disabled={busy} onClick={() => { const id = plan.plan_id!; setPlan(null); void run(async () => setResults(await confirmPlan(id))) }}>Confirm and run</button>
                <button type="button" className="btn-secondary" onClick={() => setPlan(null)}>Cancel</button>
              </div>
            )}
          </div>
        )}
        {results && (
          <ul className="mt-3 text-sm space-y-1">
            {results.map((r, i) => <li key={i}>{r.ok ? 'Queued' : 'Failed'}: {r.summary}{r.error ? ` (${r.error})` : ''}</li>)}
            <li><Link className={hubLinkClasses()} to="/platform/tasks">Follow progress in Tasks</Link></li>
          </ul>
        )}
      </MacGlassPanel>

      <MacGlassPanel title="Right-sizing and idle machines" subtitle="From recorded CPU and memory use; no model involved.">
        {noAdvice && <p className="text-sm text-[var(--text-muted)]">Nothing to suggest. A machine needs a few days of samples before it is assessed.</p>}
        <ul className="text-sm space-y-1">
          {advice?.rightsizing.map((r) => (
            <li key={`r-${r.vm_id}`}>
              <Link className={hubLinkClasses()} to={`/platform/vms/${r.vm_id}`}>{r.name}</Link>: {r.vcpus} vCPU / {r.memory_mib} MiB to {r.suggested_vcpus} vCPU / {r.suggested_memory_mib} MiB. {r.reasons.join('; ')} ({r.hours} hours of samples)
            </li>
          ))}
          {advice?.idle.map((v) => (
            <li key={`i-${v.vm_id}`}>
              <Link className={hubLinkClasses()} to={`/platform/vms/${v.vm_id}`}>{v.name}</Link>: idle, CPU averaged {v.avg_cpu_percent}% (peak {v.peak_cpu_percent}%) over {v.hours_observed} hours, about ${v.monthly_usd}/month
            </li>
          ))}
        </ul>
      </MacGlassPanel>
    </PlatformPageChrome>
  )
}
