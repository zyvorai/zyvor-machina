// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import UsageBar from '../kit/UsageBar'

export type PoolUsageItem = {
  id: string
  name: string
  storage_class: string
  tier_name?: string | null
  used_gib: number
  capacity_gib: number
  /** Pools with the same value sit on one disk. */
  backing_id?: string | null
}

/** Group pools by the disk they sit on, so shared space is drawn once. */
export function poolDisks(pools: PoolUsageItem[]): PoolUsageItem[][] {
  const disks = new Map<string, PoolUsageItem[]>()
  for (const p of pools) {
    const key = p.backing_id || p.id
    disks.set(key, [...(disks.get(key) ?? []), p])
  }
  return [...disks.values()]
}

export default function PoolUsage({ pools }: { pools: PoolUsageItem[] }) {
  return (
    <ul className="nl-disks" aria-label="Pool health">
      {poolDisks(pools).map((group) => {
        const names = group.map((p) => p.name).join(', ')
        const first = group[0]
        return (
          <li key={first.id} className="nl-machine">
            <div className="nl-machine-head">
              <span className="nl-machine-name">{names}</span>
              <span className="nl-machine-status capitalize">
                {first.storage_class}{first.tier_name ? ` · ${first.tier_name}` : ''}
              </span>
            </div>
            <UsageBar label={names} used={first.used_gib} total={first.capacity_gib} unit="GiB" />
            {group.length > 1 && <p className="nl-usage-text">These {group.length} pools share one disk.</p>}
          </li>
        )
      })}
    </ul>
  )
}
