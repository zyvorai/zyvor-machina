// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** Mirrors `validate_name` in core/src/validate.rs (VM, network and other resource names), so a bad name is caught on the first wizard step. */
const MAX_NAME_BYTES = 64

/** Why `name` cannot be a resource name, or null when it can. An empty name is not an error here: the form just waits. */
export function resourceNameProblem(name: string): string | null {
  const n = name.trim()
  if (n === '') return null
  if (new TextEncoder().encode(n).length > MAX_NAME_BYTES) return 'The name is too long (64 characters at most).'
  if (!/^[\p{L}\p{N}._-]+$/u.test(n)) {
    return 'Use letters, numbers, hyphens, dots or underscores. Spaces and other characters are not allowed.'
  }
  if (n.startsWith('-') || n.startsWith('.')) return 'The name cannot start with a hyphen or a dot.'
  return null
}

/** Why `vlan` is not a usable VLAN id, or null when it is (or is left empty for none). Mirrors the controller: 1 to 4094. */
export function vlanProblem(vlan: string): string | null {
  const v = vlan.trim()
  if (v === '') return null
  if (!/^\d+$/.test(v) || Number(v) < 1 || Number(v) > 4094) return 'A VLAN ID is a whole number from 1 to 4094.'
  return null
}

/** Why `path` cannot be the folder of a directory storage pool, or null when it can (an empty path waits). */
export function dirPathProblem(path: string): string | null {
  const p = path.trim()
  if (p === '') return null
  if (!p.startsWith('/')) return 'Use an absolute path, starting with /, for example /var/lib/libvirt/images.'
  if (p.split('/').includes('..')) return 'The path cannot contain "..".'
  return null
}
