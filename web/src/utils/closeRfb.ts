// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/**
 * Tear down a noVNC session. Calling `disconnect()` on one that has already closed (the server hangs up
 * when the VM is deleted or powered off) makes noVNC log "Tried changing state of a disconnected RFB
 * object", so a session that already reported `disconnect` is left alone. Returns whether it called disconnect.
 */
export function closeRfb(rfb: { disconnect?: () => void }, alreadyClosed: boolean): boolean {
  if (alreadyClosed || typeof rfb.disconnect !== 'function') return false
  try {
    rfb.disconnect()
  } catch {
    /* the connection went away while we were closing it */
  }
  return true
}
