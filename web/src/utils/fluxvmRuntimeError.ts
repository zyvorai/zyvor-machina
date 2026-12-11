// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { formatUserError } from './apiError'

/**
 * Message for a failed FluxVM runtime action. FluxVM refuses to start a hibernated machine from a
 * snapshot, and says so with a machine id in the text; tell the user what to do instead.
 */
export function fluxvmRuntimeError(e: unknown): string {
  const msg = formatUserError(e)
  if (/while it is hibernated/i.test(msg)) {
    return 'This machine is hibernated. Use Discard saved state first to start it from a snapshot, or Start to resume where it left off.'
  }
  return msg
}
