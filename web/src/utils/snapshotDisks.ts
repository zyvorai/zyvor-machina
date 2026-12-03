// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/**
 * Per-disk settings to send with a snapshot request. The form pre-fills every disk as `external`;
 * an internal snapshot must not carry those, or libvirt refuses it ("disk must use snapshot mode
 * 'internal'"). With no list the daemon applies the chosen storage mode to each disk.
 */
export function snapshotDisks<T>(storageMode: 'auto' | 'external' | 'internal', disks: T[]): T[] {
  return storageMode === 'internal' ? [] : disks
}
