// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useEffect, useState } from 'react'
import { platformFetch } from '../api/platform'
import { getVesselStatus } from '../api/vessel'
import type { NavFacts } from '../utils/navAvailability'

const TTL_MS = 60_000
let cached: { at: number; facts: Promise<NavFacts> } | null = null

async function load(): Promise<NavFacts> {
  const [vessel, health] = await Promise.allSettled([
    getVesselStatus(),
    platformFetch<{ component?: string; atlas?: { enabled?: boolean }; k8s_fleet?: { enabled?: boolean } }>('/api/v1/health'),
  ])
  const facts: NavFacts = {}
  if (vessel.status === 'fulfilled' && typeof vessel.value?.connected === 'boolean') {
    facts.containers = vessel.value.connected
  }
  if (health.status === 'fulfilled' && health.value?.component === 'machina-controller') {
    facts.platform = true
    facts.atlas = health.value.atlas?.enabled
    facts.k8sFleet = health.value.k8s_fleet?.enabled
  }
  return facts
}

/** Shared by the top bar, mobile sheet and search; rechecked at most once a minute. */
export function useNavFacts(active = true): NavFacts {
  const [facts, setFacts] = useState<NavFacts>({})
  useEffect(() => {
    if (!active) return
    let alive = true
    if (!cached || Date.now() - cached.at > TTL_MS) cached = { at: Date.now(), facts: load() }
    void cached.facts.then((f) => { if (alive) setFacts(f) })
    return () => { alive = false }
  }, [active])
  return facts
}
