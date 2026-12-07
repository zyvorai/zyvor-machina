// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** Background upkeep that runs on a timer; its successes are noise. */
const ROUTINE = new Set(['host.inventory', 'kubevirt.inventory'])

export function isRoutineSuccess(task: { operation: string; status: string }): boolean {
  return ROUTINE.has(task.operation) && (task.status === 'completed' || task.status === 'succeeded')
}
