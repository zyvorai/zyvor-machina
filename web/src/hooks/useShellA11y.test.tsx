// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { afterEach, describe, expect, it } from 'vitest'
import { act, cleanup, render, waitFor } from '@testing-library/react'
import { routeHeadingFallback, useMissingH1 } from './useShellA11y'

afterEach(cleanup)

function Probe({ pathname }: { pathname: string }) {
  const missing = useMissingH1(pathname)
  return missing ? <h1 data-route-heading="">fallback</h1> : null
}

describe('routeHeadingFallback', () => {
  it('uses the platform label under /platform', () => {
    expect(routeHeadingFallback('/platform/hosts', 'Hosts')).toBe('Hosts')
  })
  it('humanises the first segment elsewhere', () => {
    expect(routeHeadingFallback('/', 'x')).toBe('Dashboard')
    expect(routeHeadingFallback('/disk-images', 'x')).toBe('Disk images')
  })
})

describe('useMissingH1', () => {
  it('renders the fallback only while the page has no h1 of its own', async () => {
    const { container, unmount } = render(<Probe pathname="/vms" />)
    await waitFor(() => expect(container.querySelector('h1[data-route-heading]')).not.toBeNull())

    const real = document.createElement('h1')
    real.textContent = 'Virtual machines'
    await act(async () => {
      document.body.appendChild(real)
    })
    await waitFor(() => expect(container.querySelector('h1[data-route-heading]')).toBeNull())
    real.remove()
    unmount()
  })
})
