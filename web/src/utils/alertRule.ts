// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** Metrics whose value is a percentage, so a threshold above 100 can never be reached. */
const PERCENT_METRICS = new Set(['cpu_percent', 'mem_percent', 'storage_pool_percent'])

/** Why `value` is not a usable alert threshold for `metric`, or null when it is. */
export function alertThresholdProblem(value: string, metric: string): string | null {
  const v = value.trim()
  if (v === '' || !Number.isFinite(Number(v)) || Number(v) < 0) {
    return 'Enter a threshold of 0 or more.'
  }
  if (PERCENT_METRICS.has(metric) && Number(v) > 100) {
    return 'A percentage threshold cannot be above 100.'
  }
  return null
}

/** Why `value` is not a usable cooldown in minutes, or null when it is. */
export function alertCooldownProblem(value: string): string | null {
  const v = value.trim()
  if (!/^\d+$/.test(v) || Number(v) < 1) {
    return 'Enter a whole number of minutes, 1 or more.'
  }
  return null
}
