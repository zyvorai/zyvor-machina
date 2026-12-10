// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// Writes a .br and a .gz next to every text asset in dist/, which the daemon's static server hands out when the browser
// accepts them (tower-http ServeDir precompressed). The 6 MB UI is mostly JavaScript that compresses 4 to 5 times.
import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { join, extname } from 'node:path'
import { brotliCompressSync, gzipSync, constants } from 'node:zlib'

const root = new URL('../dist', import.meta.url).pathname
const TEXT = new Set(['.js', '.css', '.html', '.svg', '.json', '.map', '.txt', '.xml', '.wasm'])
let files = 0
let before = 0
let after = 0

function walk(dir) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name)
    if (statSync(p).isDirectory()) walk(p)
    else if (TEXT.has(extname(p)) && statSync(p).size >= 1024) {
      const buf = readFileSync(p)
      const br = brotliCompressSync(buf, { params: { [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_SIZE_HINT]: buf.length } })
      writeFileSync(p + '.br', br)
      writeFileSync(p + '.gz', gzipSync(buf, { level: 9 }))
      files++
      before += buf.length
      after += br.length
    }
  }
}
walk(root)
console.log(`precompress: ${files} files, ${(before / 1048576).toFixed(1)} MiB -> ${(after / 1048576).toFixed(1)} MiB brotli`)
