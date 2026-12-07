// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

type Notice = { id: string; kind: string; payload?: unknown }

const ALERT_SEVERITIES = new Set(['critical', 'high', 'warning'])

/**
 * Distinct unread notifications that call for action. Informational ones ("VM discovered") are
 * not alerts, and several notifications about one alert count once.
 */
export function countAlertNotices(notices: Notice[]): number {
  const seen = new Set<string>()
  for (const n of notices) {
    const payload = (n.payload ?? {}) as { severity?: unknown; alert_id?: unknown }
    const severity = typeof payload.severity === 'string' ? payload.severity.toLowerCase() : ''
    if (n.kind !== 'soc.alert' && !ALERT_SEVERITIES.has(severity)) continue
    seen.add(typeof payload.alert_id === 'string' ? payload.alert_id : n.id)
  }
  return seen.size
}

/** The one number every "Alerts" figure shows. */
export function fleetAlertCount(offlineHosts: number, failedTasks: number, notices: Notice[]): number {
  return offlineHosts + failedTasks + countAlertNotices(notices)
}
