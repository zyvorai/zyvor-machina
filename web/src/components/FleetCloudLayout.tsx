// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { Suspense } from 'react'
import { Outlet } from 'react-router'
import FleetCloudSubNav from './FleetCloudSubNav'
import PageSkeleton from './PageSkeleton'

/** Shell for every /fleet-cloud page: the section tabs render once and stay put while pages load. */
export default function FleetCloudLayout() {
  return (
    <>
      <div className="fc-nav w-full max-w-[68rem] mx-auto">
        <FleetCloudSubNav />
      </div>
      <Suspense fallback={<PageSkeleton />}>
        <Outlet />
      </Suspense>
    </>
  )
}
