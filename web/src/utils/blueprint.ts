// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** Actions the controller's run_blueprint accepts (case-sensitive). */
export const BLUEPRINT_ACTIONS = ['start', 'stop', 'backup'] as const

/** Actions that change or copy a VM, so running them needs a confirmation. */
export const DISRUPTIVE_ACTIONS = ['stop', 'backup']

/** Split a comma-separated action list, trimmed, without empty entries. */
export function parseActions(text: string): string[] {
  return text.split(',').map((a) => a.trim()).filter(Boolean)
}

/** Why a blueprint name/actions pair cannot be saved, or null when it can. */
export function blueprintProblem(name: string, actions: string[]): string | null {
  if (!name.trim()) return 'Enter a name.'
  if (actions.length === 0) return 'Add at least one action (start, stop or backup).'
  const bad = actions.filter((a) => !(BLUEPRINT_ACTIONS as readonly string[]).includes(a))
  if (bad.length > 0) return `Unknown action: ${bad.join(', ')}. Use start, stop or backup (lowercase).`
  return null
}

/** Whether running these actions needs a confirmation. */
export function needsRunConfirm(actions: string[]): boolean {
  return actions.some((a) => DISRUPTIVE_ACTIONS.includes(a))
}
