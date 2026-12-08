#!/usr/bin/env node
// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { mkdirSync, readFileSync, writeFileSync, existsSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..')
const PAGES = resolve(ROOT, 'docs/customer/pages')
const { routes } = JSON.parse(readFileSync(resolve(ROOT, 'scripts/customer-docs/routes.json'), 'utf8'))
const purposes = JSON.parse(readFileSync(resolve(ROOT, 'scripts/customer-docs/page-purposes.json'), 'utf8'))

function catDir(category) {
  return category
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '') || 'other'
}

function slug(path) {
  return path.replace(/^\//, '').replace(/\//g, '-').replace(/\?.*/, '') || 'home'
}

function guideTemplate({ title, path, category, purpose }) {
  return `# ${title}

## Purpose

${purpose}

## How to get there

- Route: \`${path}\`
- Search: press ⌘K (Ctrl+K) and type **${title}**

## What you can do

- Use filters and host or VM selectors when the page provides them.
- Open a VM, host or Fleet Cloud resource for consoles and details.
- Before creating, deleting or applying anything, check the target and that your role allows it.

If the page stays empty, check the daemon (\`/api/v1/health\`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
`
}

let written = 0
let skipped = 0
for (const r of routes) {
  const dir = catDir(r.category)
  const file = join(PAGES, dir, `${slug(r.path)}.md`)
  mkdirSync(dirname(file), { recursive: true })
  if (existsSync(file)) {
    skipped++
    continue
  }
  writeFileSync(
    file,
    guideTemplate({
      title: r.label,
      path: r.path,
      category: r.category,
      purpose: purposes[r.path] || `${r.label} page.`,
    }),
  )
  written++
}
console.log(`Wrote ${written} guides (skipped existing ${skipped})`)
