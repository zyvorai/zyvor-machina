// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** The server's limit (`spec::vm::validate_name`): 1–64 chars, first an ASCII letter or digit, then letters, digits, `-` or `_`. */
export const VM_NAME_MAX = 64

/**
 * Turn what a person typed into a name the server accepts: lower-case, every run of other characters
 * (spaces, `.`, `!`…) becomes one `-`, no leading `-`/`_`, no trailing `-`, at most 64 characters.
 * Returns '' when nothing usable is left, so the caller can fall back to a suggested name.
 */
export function toVmName(raw: string): string {
  const s = raw
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9_-]+/g, '-')
    .replace(/^[-_]+/, '')
    .slice(0, VM_NAME_MAX)
    .replace(/-+$/, '')
  return s
}

/**
 * Why a name would be refused by the daemon (`core::validate::validate_name`, used by the virt-install
 * and ISO create paths), or '' when it is fine: 1–64 characters, letters, digits, `-`, `_` and `.`.
 */
export function vmNameError(raw: string): string {
  const name = raw.trim()
  if (!name) return 'Enter a name.'
  if (name.length > VM_NAME_MAX) return `Use at most ${VM_NAME_MAX} characters.`
  if (!/^[A-Za-z0-9._-]+$/.test(name)) return 'Use only letters, digits, "-", "_" and ".".'
  return ''
}
