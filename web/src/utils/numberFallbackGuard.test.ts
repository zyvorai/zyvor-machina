// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

/**
 * `Number(x) || 60` turns an empty or invalid entry into a silent default, so a form submits a value
 * the person never typed (and a field cannot be cleared while typing). Several forms were fixed to
 * validate instead (see utils/resourceName.ts, scheduleInterval.ts). This test is a ratchet: the
 * remaining uses are listed by count and the number may only go down. When you remove one, lower
 * BASELINE; do not add new ones, validate the input and show the problem instead.
 */
const BASELINE = 34
const PATTERN = /Number\([^)]*\)\s*\|\|\s*\d+/

function sourceFiles(dir: string, out: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name)
    if (statSync(p).isDirectory()) sourceFiles(p, out)
    else if (/\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name)) out.push(p)
  }
  return out
}

describe('number fallbacks in forms', () => {
  it('does not add new `Number(x) || N` defaults', () => {
    const hits: string[] = []
    for (const f of sourceFiles(join(__dirname, '..'))) {
      readFileSync(f, 'utf8').split('\n').forEach((line, i) => {
        if (PATTERN.test(line)) hits.push(`${f.split('/src/')[1]}:${i + 1}`)
      })
    }
    expect(hits.length, `new fallbacks (baseline ${BASELINE}):\n${hits.join('\n')}`).toBeLessThanOrEqual(BASELINE)
  })
})
