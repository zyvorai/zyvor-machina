// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/**
 * libvirt reports its version as one integer, `major * 1_000_000 + minor * 1_000 + release`
 * (libvirt 12.0.0 is 12000000). Show it as "12.0.0"; a value that is already readable
 * ("10.2.1", "libvirt 9") or empty is returned unchanged.
 */
export function formatLibvirtVersion(raw: string | number | null | undefined): string {
  const s = String(raw ?? '').trim()
  if (!/^\d{4,}$/.test(s)) return s
  const n = Number(s)
  return `${Math.floor(n / 1_000_000)}.${Math.floor((n % 1_000_000) / 1_000)}.${n % 1_000}`
}
