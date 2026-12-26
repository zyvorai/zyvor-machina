// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import type { ComponentProps } from 'react'
import PageLayout from './PageLayout'

/** PageLayout with the hero look shared by every Fleet Cloud page. */
export default function FleetCloudPage({ className, ...props }: ComponentProps<typeof PageLayout>) {
  return <PageLayout {...props} className={`apple-page--hero hub-page fc-page ${className ?? ''}`} />
}
