// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** Why the memory sizing form cannot be applied, or null when it can. Both fields are whole GiB. */
export function memorySizingProblem(currentGiB: string, maxGiB: string): string | null {
  const whole = (v: string) => /^\d+$/.test(v.trim()) && Number(v) >= 1
  if (!whole(currentGiB) || !whole(maxGiB)) return 'Enter whole numbers of GiB, 1 or more, in both fields.'
  if (Number(currentGiB) > Number(maxGiB)) return 'Current memory cannot be higher than the maximum.'
  return null
}
