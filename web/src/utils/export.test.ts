// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { csvEscape, toCSV } from './export'

describe('csvEscape', () => {
  it('neutralises formula injection', () => {
    expect(csvEscape('=1+1')).toBe("'=1+1")
    expect(csvEscape('@SUM(A1)')).toBe("'@SUM(A1)")
  })
  it('quotes commas, quotes, newlines and carriage returns', () => {
    expect(csvEscape('a,b')).toBe('"a,b"')
    expect(csvEscape('say "hi"')).toBe('"say ""hi"""')
    expect(csvEscape('a\nb')).toBe('"a\nb"')
    expect(csvEscape('a\rb')).toBe('"a\rb"')
  })
  it('leaves plain text alone', () => {
    expect(csvEscape('web-1')).toBe('web-1')
  })
})

describe('toCSV', () => {
  it('uses the union of keys across rows', () => {
    expect(toCSV([{ a: 1 }, { a: 2, b: 'x' }])).toBe('a,b\n1,\n2,x')
  })
  it('JSON-encodes nested values and blanks null/undefined', () => {
    expect(toCSV([{ n: null, t: ['a', 'b'] }])).toBe('n,t\n,"[""a"",""b""]"')
  })
  it('guards formulas in cells', () => {
    expect(toCSV([{ name: '=cmd' }])).toBe("name\n'=cmd")
  })
  it('is just a header-less empty string for no rows', () => {
    expect(toCSV([])).toBe('')
  })
})
