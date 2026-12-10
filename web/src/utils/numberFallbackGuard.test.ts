// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'

/**
 * `Number(x) || 60` turns an empty or invalid entry into a silent default, so a form submits a value
 * the person never typed (and a field cannot be cleared while typing). Several forms were fixed to
 * validate instead (see utils/resourceName.ts, scheduleInterval.ts). This test is a ratchet: the
 * remaining uses are listed by count and the number may only go down. When you remove one, lower
 * BASELINE; do not add new ones, validate the input and show the problem instead.
 */
const BASELINE = 30
const PATTERN = /Number\([^)]*\)\s*\|\|\s*\d+/

const SOURCES = import.meta.glob(['../**/*.ts', '../**/*.tsx', '!../**/*.test.ts', '!../**/*.test.tsx'], {
  query: '?raw',
  import: 'default',
  eager: true,
}) as Record<string, string>

describe('number fallbacks in forms', () => {
  it('does not add new `Number(x) || N` defaults', () => {
    const hits: string[] = []
    for (const [file, text] of Object.entries(SOURCES)) {
      text.split('\n').forEach((line: string, i: number) => {
        if (PATTERN.test(line)) hits.push(`${file}:${i + 1}`)
      })
    }
    expect(hits.length, `new fallbacks (baseline ${BASELINE}):\n${hits.join('\n')}`).toBeLessThanOrEqual(BASELINE)
  })
})
