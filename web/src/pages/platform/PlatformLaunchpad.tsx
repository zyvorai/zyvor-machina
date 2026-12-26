// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// Launchpad — superseded by Blueprints before it shipped. Kept as a real route
// so old links explain where to go instead of falling through to the platform 404.

import { Link } from 'react-router'
import { Rocket } from 'lucide-react'
import PlatformPageChrome from '../../components/platform/PlatformPageChrome'

export default function PlatformLaunchpad() {
  return (
    <PlatformPageChrome
      compact
      eyebrow="Platform"
      title="Launchpad"
      className="apple-page--hero hub-page"
      subtitle="Launchpad is now part of Blueprints."
      icon={<Rocket className="w-6 h-6 text-[var(--text-secondary)]" />}
    >
      <div className="text-center">
        <Link to="/platform/blueprints" className="btn-primary text-sm inline-flex items-center gap-1">
          Go to Blueprints
        </Link>
      </div>
    </PlatformPageChrome>
  )
}
