// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import type { PlatformHost } from '../api/platform'

export type HostCloudFields = Pick<PlatformHost, 'cloud_provider' | 'cloud_region' | 'cloud_zone' | 'cloud_instance_type' | 'cloud_spot'>

const PROVIDER_LABEL: Record<string, string> = {
  aws: 'AWS', gcp: 'GCP', azure: 'Azure', digitalocean: 'DigitalOcean', oci: 'OCI',
}

export function providerLabel(p?: string | null): string {
  if (!p) return ''
  return PROVIDER_LABEL[p] ?? p.toUpperCase()
}

/** Chips for one host: provider, region, zone, spot. Empty for a machine that is not on a recognised cloud. */
export function cloudChips(h: Partial<HostCloudFields>): Array<{ key: string; text: string; kind: 'provider' | 'place' | 'spot' }> {
  const out: Array<{ key: string; text: string; kind: 'provider' | 'place' | 'spot' }> = []
  if (h.cloud_provider) out.push({ key: 'provider', text: providerLabel(h.cloud_provider), kind: 'provider' })
  if (h.cloud_region) out.push({ key: 'region', text: h.cloud_region, kind: 'place' })
  if (h.cloud_zone && h.cloud_zone !== h.cloud_region) out.push({ key: 'zone', text: h.cloud_zone, kind: 'place' })
  if (h.cloud_spot) out.push({ key: 'spot', text: 'Spot', kind: 'spot' })
  return out
}

export type CloudFilter = { provider: string; zone: string }
export const NO_CLOUD_FILTER: CloudFilter = { provider: '', zone: '' }

export function matchesCloudFilter(h: Partial<HostCloudFields>, f: CloudFilter): boolean {
  if (f.provider && (h.cloud_provider ?? '') !== f.provider) return false
  if (f.zone && (h.cloud_zone ?? '') !== f.zone) return false
  return true
}

/** Providers and zones present in the fleet, for the filter menus. */
export function cloudFilterOptions(hosts: Array<Partial<HostCloudFields>>): { providers: string[]; zones: string[] } {
  const providers = new Set<string>()
  const zones = new Set<string>()
  for (const h of hosts) {
    if (h.cloud_provider) providers.add(h.cloud_provider)
    if (h.cloud_zone) zones.add(h.cloud_zone)
  }
  return { providers: [...providers].sort(), zones: [...zones].sort() }
}

/** Label/value rows for the host detail "Cloud" group. Empty off-cloud, so the group is not drawn. */
export function cloudFacts(h: Partial<HostCloudFields> & { cloud_instance_id?: string }): Array<{ label: string; value: string }> {
  if (!h.cloud_provider) return []
  const rows: Array<{ label: string; value: string }> = [{ label: 'Provider', value: providerLabel(h.cloud_provider) }]
  if (h.cloud_region) rows.push({ label: 'Region', value: h.cloud_region })
  if (h.cloud_zone) rows.push({ label: 'Zone (failure domain)', value: h.cloud_zone })
  if (h.cloud_instance_type) rows.push({ label: 'Instance type', value: h.cloud_instance_type })
  if (h.cloud_instance_id) rows.push({ label: 'Instance id', value: h.cloud_instance_id })
  rows.push({ label: 'Capacity', value: h.cloud_spot ? 'Spot (the provider can reclaim it)' : 'On demand' })
  return rows
}
