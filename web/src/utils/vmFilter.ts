// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import type { VmInfo } from '../api/vm'

/** Normalised state of a VM row, `unknown` when the daemon sent none. */
export function vmStateOf(v: Pick<VmInfo, 'state'>): string {
  return (v.state ?? 'unknown').toString().toLowerCase() || 'unknown'
}

/** Distinct states present in a list, sorted, for the state filter dropdown. */
export function vmStatesPresent(vms: Pick<VmInfo, 'state'>[]): string[] {
  return Array.from(new Set(vms.map(vmStateOf))).sort()
}

export interface VmFilter {
  /** Free text: matches name, state, guest IP and tag names (case-insensitive substring). */
  search: string
  /** Exact state (`running`, `shutoff`, ...); empty for all. */
  state: string
  /** Exact tag name; empty for all. */
  tag: string
}

/**
 * Filter VM rows. `tagsOf` returns the tag names for a row (kept as a callback because tags are
 * loaded separately from the VM list and keyed by scope).
 */
export function filterVms<T extends VmInfo>(
  vms: T[],
  f: VmFilter,
  tagsOf: (v: T) => string[] = () => [],
): T[] {
  const q = f.search.trim().toLowerCase()
  const state = f.state.trim().toLowerCase()
  return vms.filter((v) => {
    const tags = tagsOf(v)
    if (state && vmStateOf(v) !== state) return false
    if (f.tag && !tags.includes(f.tag)) return false
    if (!q) return true
    return (
      (v.name ?? '').toString().toLowerCase().includes(q) ||
      vmStateOf(v).includes(q) ||
      (v.guest_ip ?? '').toLowerCase().includes(q) ||
      tags.some((t) => t.toLowerCase().includes(q))
    )
  })
}
