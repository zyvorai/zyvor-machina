// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { hasPageLabel } from './pageLabels'

const RECENT_KEY = 'machina-recent-pages'
const MAX_RECENT = 8

/** VM detail routes use recentVMs instead. */
function isVmDetailPath(path: string): boolean {
  return /^\/vms\/[^/]+(\/console(hub)?)?$/.test(path)
}

/**
 * Only pages with a registered label are worth listing. A detail page such as /platform/vms/<id> would show a
 * raw id and outlive the VM, and a redirect alias such as /platform/alerts would list the page twice.
 */
function isListable(path: string): boolean {
  return path.startsWith('/') && path !== '/login' && !isVmDetailPath(path) && hasPageLabel(path)
}

function loadRecent(): string[] {
  try {
    const raw = localStorage.getItem(RECENT_KEY)
    if (!raw) return []
    const parsed = JSON.parse(raw) as unknown
    return Array.isArray(parsed) ? parsed.filter((p): p is string => typeof p === 'string') : []
  } catch {
    return []
  }
}

function saveRecent(paths: string[]) {
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(paths))
  } catch {
    /* ignore */
  }
}

export function recordRecentPage(path: string) {
  const normalized = path.split('?')[0] || '/'
  if (!isListable(normalized)) return

  const current = loadRecent().filter((p) => p !== normalized)
  current.unshift(normalized)
  saveRecent(current.slice(0, MAX_RECENT))
}

export function getRecentPages(): string[] {
  // Entries saved before this rule (a deleted VM's page, an alias) are dropped on read.
  return loadRecent().filter(isListable)
}
