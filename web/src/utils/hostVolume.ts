// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/**
 * Payload for the host `storage.volume.create` libvirt action. The agent reads the size from
 * `capacity_gb` (the controller's pool route uses the same key); any other key is ignored and
 * the agent silently clamps a missing size to 1 GiB.
 */
export function volumeCreatePayload(pool: string, name: string, sizeGiB: string | number) {
  return { pool, name: name.trim(), capacity_gb: Number(sizeGiB) }
}
