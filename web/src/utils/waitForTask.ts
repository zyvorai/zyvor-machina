// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

const FINISHED = new Set(['completed', 'succeeded', 'failed', 'cancelled', 'canceled'])

export function isTaskFinished(status: string | undefined): boolean {
  return FINISHED.has((status ?? '').toLowerCase())
}

/**
 * Polls a queued task until it finishes, so a page can reload once the change has actually
 * happened instead of right after it was queued. Resolves with the final status and message, or
 * status `timeout` when it is still going after `timeoutMs`. A failed lookup is retried, not treated as the end.
 */
export interface FinishedTask {
  /** `completed`, `failed`, `cancelled`, or `timeout` when it was still running. */
  status: string
  message?: string | null
}

export async function waitForTask(
  getStatus: () => Promise<{ status: string; message?: string | null }>,
  opts: { intervalMs?: number; timeoutMs?: number; sleep?: (ms: number) => Promise<void> } = {},
): Promise<FinishedTask> {
  const intervalMs = opts.intervalMs ?? 1500
  const timeoutMs = opts.timeoutMs ?? 90_000
  const sleep = opts.sleep ?? ((ms: number) => new Promise<void>((r) => setTimeout(r, ms)))
  let waited = 0
  for (;;) {
    try {
      const { status, message } = await getStatus()
      if (isTaskFinished(status)) return { status: status.toLowerCase(), message }
    } catch {
      // keep waiting: a blip in the lookup must not make the page give up
    }
    if (waited >= timeoutMs) return { status: 'timeout' }
    await sleep(intervalMs)
    waited += intervalMs
  }
}

/**
 * The reason a task failed, for a toast. The agent's errors reach the task row as
 * `code: 'Internal error', message: "Invalid input: Cannot delete …"`; keep just the sentence.
 */
export function taskFailureReason(message: string | null | undefined): string {
  const text = (message ?? '').trim()
  if (!text) return 'see the task for details'
  const inner = text.match(/message:\s*"([^"]+)"/)?.[1] ?? text
  return inner.replace(/^Invalid input:\s*/i, '').trim()
}
