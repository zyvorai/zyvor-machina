// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { formatUserError } from './apiError'

/**
 * Turn a sign-in failure into a message that says what to do next. Presentation only: it does
 * not change what the daemon accepts or rejects.
 */
export function describeLoginError(e: unknown, opts: { ldap?: boolean } = {}): string {
  const base = formatUserError(e) || 'Login failed'
  const lower = base.toLowerCase()
  if (lower.includes('invalid username or password')) {
    return opts.ldap
      ? 'Invalid username or password. Check both, using your directory (LDAP/AD) or host account. If it keeps failing, ask your administrator.'
      : 'Invalid username or password. Use an existing system account on the machina host (PAM), not a console-only name. Administrators can run `sudo machinactl show-login` on the host to see the sign-in details.'
  }
  if (lower.includes('http 429') || lower.includes('too many')) {
    return 'Too many sign-in attempts. Wait a minute, then try again.'
  }
  if (lower.includes('only available when machina-daemon runs on linux') || lower.includes('pam_unavailable')) {
    return `${base}. Run the daemon on a Linux host, or configure LDAP or SSO.`
  }
  return base
}
