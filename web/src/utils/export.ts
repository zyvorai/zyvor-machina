// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

export function downloadJSON(data: unknown, filename: string) {
  const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = filename
  a.click()
  URL.revokeObjectURL(url)
}

export function downloadText(text: string, filename: string, type = 'text/plain') {
  const url = URL.createObjectURL(new Blob([text], { type }))
  const a = document.createElement('a')
  a.href = url
  a.download = filename
  a.click()
  URL.revokeObjectURL(url)
}

/**
 * Neutralize CSV/Excel formula injection: values here can originate from
 * user-controlled data (VM names, audit actors, event messages) and this
 * file is served as a download for humans to open in Excel/Sheets/Numbers.
 * A cell starting with =, +, -, or @ is interpreted as a formula by those
 * tools (e.g. `=cmd|'/c calc'!A1`), so prefix a neutralizing apostrophe
 * before applying the existing quote/comma/newline escaping.
 */
export function csvEscape(val: string): string {
  const guarded = /^[=+\-@]/.test(val) ? `'${val}` : val
  return /[,"\r\n]/.test(guarded) ? `"${guarded.replace(/"/g, '""')}"` : guarded
}

function csvCell(v: unknown): string {
  if (v == null) return ''
  // Nested values (arrays, objects) would otherwise become "[object Object]".
  return csvEscape(typeof v === 'object' ? JSON.stringify(v) : String(v))
}

/**
 * Build CSV text from rows. Columns are the union of all row keys in first-seen order, so a row
 * that has a field the first row lacks is not silently dropped. Nested values are JSON-encoded.
 */
export function toCSV(data: Record<string, unknown>[]): string {
  const headers: string[] = []
  const seen = new Set<string>()
  for (const row of data) {
    for (const k of Object.keys(row)) {
      if (!seen.has(k)) { seen.add(k); headers.push(k) }
    }
  }
  const rows = data.map((row) => headers.map((h) => csvCell(row[h])).join(','))
  return [headers.map(csvEscape).join(','), ...rows].join('\n')
}

export function downloadCSV(data: Record<string, unknown>[], filename: string) {
  if (data.length === 0) return
  const blob = new Blob([toCSV(data)], { type: 'text/csv' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = filename
  a.click()
  URL.revokeObjectURL(url)
}
