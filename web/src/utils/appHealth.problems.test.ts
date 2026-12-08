// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { appHealth, appProblems } from './appHealth'

const dep = (name: string, namespace: string, ready: number, replicas = 1) => ({
  metadata: { name, namespace },
  spec: { replicas },
  status: { readyReplicas: ready },
})
const problems = (rows: ReturnType<typeof dep>[], stale = false) => appProblems({ ...appHealth(rows), stale })

describe('appProblems', () => {
  it('names the one app that is down', () => {
    expect(problems([dep('gw', 'setura', 0), dep('web', 'website', 1)])).toEqual(['setura/gw is down'])
  })
  it('counts several, and cluster services separately', () => {
    expect(problems([dep('a', 'x', 0), dep('b', 'x', 1, 2), dep('dns', 'kube-system', 0)])).toEqual([
      '2 apps not ready',
      '1 cluster service not ready',
    ])
  })
  it('ignores deployments scaled to zero on purpose', () => {
    expect(problems([dep('a', 'x', 0, 0), dep('dns', 'kube-system', 0, 0)])).toEqual([])
  })
  it('does not vouch for stale rows, and stays quiet without a cluster', () => {
    expect(problems([dep('a', 'x', 1)], true)).toEqual(['App status unavailable'])
    expect(problems([], true)).toEqual([])
  })
})
