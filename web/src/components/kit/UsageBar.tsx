// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/** How full something is: a labelled bar that turns amber at 75% and red at 90%. */
export default function UsageBar({ label, used, total, unit }: { label: string; used: number; total: number; unit: string }) {
  const pct = total > 0 ? Math.min(100, (used / total) * 100) : null
  const tone = pct == null ? 'ok' : pct >= 90 ? 'full' : pct >= 75 ? 'high' : 'ok'
  return (
    <div className="nl-usage" role="img" aria-label={pct == null ? `${label}: size unknown` : `${label}: ${Math.round(pct)} percent used`}>
      <div className="nl-usage-track" data-tone={tone}>
        <i style={{ width: `${pct ?? 0}%` }} />
      </div>
      <p className="nl-usage-text">
        {pct == null ? 'Size not reported' : `${used} of ${total} ${unit} used · ${Math.round(pct)}% · ${Math.max(0, total - used)} ${unit} free`}
      </p>
    </div>
  )
}
