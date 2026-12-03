// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/// <reference types="vite/client" />
import { describe, expect, it } from 'vitest'

const sources = import.meta.glob<string>('../**/*.tsx', { query: '?raw', import: 'default', eager: true })
const css = Object.values(
  import.meta.glob<string>('./netra-look.css', { query: '?raw', import: 'default', eager: true }),
)[0]

describe('page dialogs', () => {
  // `position: fixed` dialogs live inside these wrappers. A transform animation that keeps filling
  // would make the wrapper their containing block and clip them to the page.
  it('page entry animations do not stay applied', () => {
    const uses = css.match(/animation:\s*nl-fade-rise[^;]*;/g) ?? []
    expect(uses.length).toBeGreaterThan(0)
    for (const rule of uses) expect(rule).not.toMatch(/\b(both|forwards)\b/)
  })

  it('floating panels have an opaque surface', () => {
    expect(Object.keys(sources).length).toBeGreaterThan(50)
    const translucent = Object.entries(sources)
      .filter(([, text]) =>
        text.split('\n').some((line) => line.includes('shadow-2xl') && line.includes('bg-[var(--apple-fill-tertiary)]')),
      )
      .map(([file]) => file)
    expect(translucent).toEqual([])
  })
})
