// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { appHealth } from './appHealth'

const d = (namespace: string, name: string, replicas: number, readyReplicas?: number) =>
  ({ metadata: { namespace, name }, spec: { replicas }, status: { readyReplicas } })

describe('app health', () => {
  it('lists problems first and counts cluster services together', () => {
    const { apps, system } = appHealth([d('a', 'ok', 1, 1), d('web', 'site', 1), d('z', 'off', 0), d('b', 'half', 2, 1), d('kube-system', 'dns', 1, 1)])
    expect(apps.map((a) => `${a.key}:${a.state}`)).toEqual(['b/half:degraded', 'web/site:down', 'z/off:stopped', 'a/ok:up'])
    expect(system).toEqual({ up: 1, total: 1, failing: 0 })
  })
})
