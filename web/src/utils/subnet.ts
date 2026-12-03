// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** A /24 prefix as the network form takes it: three octets, e.g. `192.168.100`. */
export function isSubnetPrefix(value: string): boolean {
  const parts = value.split('.')
  return parts.length === 3 && parts.every((p) => /^\d{1,3}$/.test(p) && Number(p) <= 255)
}

/**
 * Move an address along when the subnet prefix changes. Addresses outside the old prefix (typed by
 * hand) and half-typed prefixes are left alone.
 */
export function rebaseAddress(address: string, oldPrefix: string, newPrefix: string): string {
  if (!isSubnetPrefix(newPrefix) || !address.startsWith(`${oldPrefix}.`)) return address
  return newPrefix + address.slice(oldPrefix.length)
}
