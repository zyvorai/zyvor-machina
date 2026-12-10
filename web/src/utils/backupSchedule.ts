// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** The controller accepts an interval of 1 to 720 hours and a retain count of 0 to 1000. */
export function backupIntervalProblem(value: string): string | null {
  if (!/^\d+$/.test(value.trim())) return 'Enter a whole number of hours from 1 to 720.'
  const n = Number(value)
  return n >= 1 && n <= 720 ? null : 'Enter a whole number of hours from 1 to 720.'
}

export function backupRetainProblem(value: string): string | null {
  if (!/^\d+$/.test(value.trim())) return 'Enter a whole number from 0 to 1000 (0 keeps every backup).'
  return Number(value) <= 1000 ? null : 'Enter a whole number from 0 to 1000 (0 keeps every backup).'
}

/** A desktop pool holds 1 to 100 desktops. */
export function poolSizeProblem(value: string): string | null {
  if (!/^\d+$/.test(value.trim())) return 'Enter a whole number from 1 to 100.'
  const n = Number(value)
  return n >= 1 && n <= 100 ? null : 'Enter a whole number from 1 to 100.'
}
