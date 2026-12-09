// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/**
 * Check a notification channel target before it is sent. Returns a message, or null when the target looks
 * usable. The controller still has the last word (it also refuses private and loopback addresses).
 */
export function channelTargetProblem(kind: string, target: string): string | null {
  const value = target.trim()
  if (!value) return null // an empty box is not an error yet; the Add button stays disabled
  if (kind === 'email') {
    return /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(value) ? null : 'Enter an email address like you@example.com.'
  }
  let url: URL
  try {
    url = new URL(value)
  } catch {
    return 'Enter a full URL starting with https://.'
  }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return 'The URL must start with http:// or https://.'
  if (!url.hostname) return 'The URL has no host.'
  return null
}
