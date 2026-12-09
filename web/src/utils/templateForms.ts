// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** A VM name as the controller accepts it: 1-64 characters, a letter or digit first, then letters, digits, - or _. */
export function vmNameProblem(name: string): string | null {
  const v = name.trim()
  if (!v) return 'Enter a name.'
  if (v.length > 64) return 'The name can be at most 64 characters.'
  if (!/^[A-Za-z0-9][A-Za-z0-9_-]*$/.test(v)) return 'Use letters, digits, - and _ only, starting with a letter or digit.'
  return null
}

/** What publishing a template needs: a name, a version and an absolute disk path. Null means ready. */
export function templatePublishProblem(name: string, version: string, disk: string): string | null {
  if (!name.trim()) return 'Enter a template name.'
  if (!/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(name.trim())) return 'The name can use letters, digits, . - and _ only.'
  if (!version.trim()) return 'Enter a version.'
  if (!disk.trim().startsWith('/')) return 'The disk path must be absolute, like /var/lib/libvirt/images/base.qcow2.'
  return null
}
