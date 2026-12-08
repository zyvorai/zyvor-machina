// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** One-line advice under the Command Center. A guest IP stays recorded after power-off,
 * so the power state is checked before saying anything is reachable. */
export function commandCenterHint(state: string, healthScore: number | null, guestIp?: string | null): string {
  if (healthScore != null && healthScore < 70) return 'Health score is low. Review backups and guest agent connectivity.'
  if (state === 'paused') return 'Machine is paused. Resume it to use the console and SSH.'
  if (state === 'shutoff' || state === 'shut off') return 'Machine is powered off. Start it to use the console and SSH.'
  if (state !== 'running') return 'Machine is not running. Check its state before connecting.'
  return guestIp ? 'Machine is reachable. Console and SSH are ready.' : 'No guest IP yet. Check network and guest tools.'
}
