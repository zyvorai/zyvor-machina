// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { cloudChips, cloudFilterOptions, matchesCloudFilter, providerLabel } from './hostCloud'

describe('hostCloud', () => {
  it('shows nothing for a machine that is not on a cloud', () => {
    expect(cloudChips({})).toEqual([])
    expect(cloudChips({ cloud_provider: '', cloud_region: '', cloud_zone: '', cloud_spot: false })).toEqual([])
  })
  it('lists provider, region, zone and spot', () => {
    expect(cloudChips({ cloud_provider: 'aws', cloud_region: 'us-east-1', cloud_zone: 'us-east-1b', cloud_spot: true }).map((c) => c.text))
      .toEqual(['AWS', 'us-east-1', 'us-east-1b', 'Spot'])
  })
  it('does not repeat a zone that equals the region', () => {
    expect(cloudChips({ cloud_provider: 'gcp', cloud_region: 'x', cloud_zone: 'x' }).map((c) => c.text)).toEqual(['GCP', 'x'])
  })
  it('names unknown providers instead of hiding them', () => {
    expect(providerLabel('foo')).toBe('FOO')
    expect(providerLabel('')).toBe('')
  })
  it('filters by provider and zone together', () => {
    const a = { cloud_provider: 'aws', cloud_zone: 'z1' }
    const b = { cloud_provider: 'aws', cloud_zone: 'z2' }
    const c = {}
    expect([a, b, c].filter((h) => matchesCloudFilter(h, { provider: 'aws', zone: '' }))).toEqual([a, b])
    expect([a, b, c].filter((h) => matchesCloudFilter(h, { provider: 'aws', zone: 'z2' }))).toEqual([b])
    expect([a, b, c].filter((h) => matchesCloudFilter(h, { provider: '', zone: '' }))).toHaveLength(3)
  })
  it('offers only what the fleet has', () => {
    expect(cloudFilterOptions([{ cloud_provider: 'gcp', cloud_zone: 'b' }, { cloud_provider: 'aws', cloud_zone: 'a' }, {}])).toEqual({ providers: ['aws', 'gcp'], zones: ['a', 'b'] })
  })
})

describe('cloudFacts', () => {
  it('lists the facts of a cloud host and nothing off-cloud', async () => {
    const { cloudFacts } = await import('./hostCloud')
    expect(cloudFacts({})).toEqual([])
    const rows = cloudFacts({ cloud_provider: 'gcp', cloud_region: 'us-central1', cloud_zone: 'us-central1-a', cloud_spot: true })
    expect(rows.map((r) => r.label)).toEqual(['Provider', 'Region', 'Zone (failure domain)', 'Capacity'])
    expect(rows[0].value).toBe('GCP')
    expect(rows[3].value).toContain('Spot')
  })
})
