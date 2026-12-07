// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

type Pool = { capacity_gib: number; used_gib: number; backing_id?: string | null }

/** Capacity and use over pools, counting a filesystem shared by several pools once. */
export function storageTotals(pools: Pool[]): { capacity: number; used: number } {
  const seen = new Set<string>()
  let capacity = 0
  let used = 0
  for (const p of pools) {
    if (p.backing_id) {
      if (seen.has(p.backing_id)) continue
      seen.add(p.backing_id)
    }
    capacity += p.capacity_gib
    used += p.used_gib
  }
  return { capacity, used }
}
