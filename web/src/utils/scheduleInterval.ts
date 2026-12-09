// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** The controller accepts 1 minute to 30 days (`create_scheduled_job`). */
export const MAX_INTERVAL_MINUTES = 60 * 24 * 30

/** Why `value` is not a usable job interval in minutes, or null when it is. */
export function scheduleIntervalProblem(value: string): string | null {
  const v = value.trim()
  if (!/^\d+$/.test(v) || Number(v) < 1 || Number(v) > MAX_INTERVAL_MINUTES) {
    return `Enter a whole number of minutes from 1 to ${MAX_INTERVAL_MINUTES.toLocaleString('en-US')}.`
  }
  return null
}
