// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/**
 * Isometric illustration: one slab per host (up to three) with a grid of guest tiles on top.
 * Decorative; the same figures are written out beside it.
 */
const SLOTS: Array<[number, number]> = [
  [0, 0], [1, 0], [0, 1], [2, 0], [1, 1], [0, 2], [2, 1], [1, 2], [2, 2],
]

// Isometric projection of a grid cell onto the top face.
const at = (c: number, r: number) => ({ x: 260 + (c - r) * 52, y: 40 + (c + r) * 30 })

const diamond = (x: number, y: number, w: number, h: number) =>
  `M${x} ${y}L${x + w} ${y + h}L${x} ${y + 2 * h}L${x - w} ${y + h}Z`

function Slab({ y, online }: { y: number; online: boolean }) {
  return (
    <g className="mc-art-slab" data-online={online}>
      <path className="mc-art-left" d={`M80 ${y + 104}L260 ${y + 208}V${y + 232}L80 ${y + 128}Z`} />
      <path className="mc-art-right" d={`M440 ${y + 104}L260 ${y + 208}V${y + 232}L440 ${y + 128}Z`} />
      <path className="mc-art-top" d={diamond(260, y, 180, 104)} />
      <circle className="mc-art-led" cx={238} cy={y + 207} r={4} />
    </g>
  )
}

export default function MissionControlHeroArt({
  hosts,
  online,
  running,
}: {
  hosts: number
  online: number
  running: number
}) {
  const slabs = Math.min(3, Math.max(1, hosts))
  const top = 36
  const filled = Math.min(running, SLOTS.length)
  return (
    <svg
      className="mc-art"
      viewBox={`0 0 520 ${top + 244 + (slabs - 1) * 46}`}
      aria-hidden="true"
      focusable="false"
      data-testid="mission-control-hero-art"
    >
      {Array.from({ length: slabs }, (_, i) => slabs - 1 - i).map((i) => (
        <Slab key={i} y={top + i * 46} online={i < Math.max(online, 0)} />
      ))}
      {SLOTS.map(([c, r], i) => {
        const p = at(c, r)
        const y = p.y + top - 8
        return (
          <g key={`${c}-${r}`} className="mc-art-guest" data-on={i < filled} style={{ animationDelay: `${i * 70}ms` }}>
            {i < filled ? (
              <>
                <path className="mc-art-guest-left" d={`M${p.x - 38} ${y + 22}L${p.x} ${y + 44}V${y + 56}L${p.x - 38} ${y + 34}Z`} />
                <path className="mc-art-guest-right" d={`M${p.x + 38} ${y + 22}L${p.x} ${y + 44}V${y + 56}L${p.x + 38} ${y + 34}Z`} />
                <path className="mc-art-guest-top" d={diamond(p.x, y, 38, 22)} />
              </>
            ) : (
              <path className="mc-art-guest-empty" d={diamond(p.x, y + 12, 38, 22)} />
            )}
          </g>
        )
      })}
    </svg>
  )
}
