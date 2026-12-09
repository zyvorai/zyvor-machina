// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/**
 * The state to show for a VM. A VM that is still being created has no libvirt domain yet, so its
 * observed state stays "unknown" for a minute or two; the lifecycle phase ("creating") says what is
 * actually going on, so it is shown in place of the unknown.
 */
export function vmDisplayState(
  observed: string | null | undefined,
  phase: string | null | undefined,
): string {
  const o = (observed ?? '').trim().toLowerCase()
  const p = (phase ?? '').trim().toLowerCase()
  if ((o === '' || o === 'unknown') && p !== '' && p !== 'idle' && p !== 'unknown') return p
  return observed && observed.trim() !== '' ? observed : 'unknown'
}
