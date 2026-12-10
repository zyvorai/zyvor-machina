// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** Limits the controller enforces for migration waves (controller/src/engine/migration_waves.rs). */
export const WAVE_MAX_ITEMS = 200
export const WAVE_MAX_PARALLEL = 20
export const WAVE_PLANNED_AT_MAX = 64

/** A wave name is a machina name: 1-64 characters, letters and digits first, then letters, digits, - or _. */
export function waveNameProblem(name: string): string | null {
  const v = name.trim()
  if (!v) return null
  if (v.length > 64) return 'The name can be at most 64 characters.'
  if (!/^[A-Za-z0-9][A-Za-z0-9_-]*$/.test(v)) return 'Use letters, digits, - and _ only, starting with a letter or digit.'
  return null
}

/** How many migrations run at once: a whole number from 1 to 20. */
export function waveParallelProblem(value: string): string | null {
  if (!/^\d+$/.test(value.trim())) return `Enter a whole number from 1 to ${WAVE_MAX_PARALLEL}.`
  const n = Number(value)
  return n >= 1 && n <= WAVE_MAX_PARALLEL ? null : `Enter a whole number from 1 to ${WAVE_MAX_PARALLEL}.`
}
