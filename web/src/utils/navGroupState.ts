// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** Which navigation groups the person left open or closed, remembered per browser. */
const KEY = 'machina.nav.groups'

export type NavGroupState = Record<string, boolean>

export function loadNavGroupState(): NavGroupState {
  try {
    const raw = localStorage.getItem(KEY)
    if (!raw) return {}
    const parsed: unknown = JSON.parse(raw)
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return {}
    const out: NavGroupState = {}
    for (const [id, open] of Object.entries(parsed as Record<string, unknown>)) {
      if (typeof open === 'boolean') out[id] = open
    }
    return out
  } catch {
    return {}
  }
}

export function saveNavGroupState(state: NavGroupState): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(state))
  } catch {
    /* storage unavailable or full: the choice just is not remembered */
  }
}

/** Open if the person chose so; otherwise open only when it holds the current page. */
export function isNavGroupOpen(state: NavGroupState, id: string, holdsCurrentPage: boolean): boolean {
  return state[id] ?? holdsCurrentPage
}
