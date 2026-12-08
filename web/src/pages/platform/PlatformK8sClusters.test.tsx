// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { cleanup, render, screen } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { ReactNode } from 'react'
import PlatformK8sClusters from './PlatformK8sClusters'

const list = vi.hoisted(() => vi.fn())
vi.mock('../../api/platformFleetFeatures', () => ({ listK8sClusters: list }))
vi.mock('../../api/platform', () => ({ listPlatformHosts: async () => [] }))
vi.mock('../../components/platform/PlatformPageChrome', () => ({
  default: ({ children, error }: { children: ReactNode; error?: string | null }) => <main>{error && <p role="alert">{error}</p>}{children}</main>,
  PlatformBackLink: () => null,
}))
vi.mock('../../contexts/ToastContext', () => ({ useToastContext: () => ({ success: vi.fn(), error: vi.fn() }) }))

afterEach(cleanup)
beforeEach(() => { list.mockReset() })

it('explains that the feature is off and hides the create form', async () => {
  list.mockRejectedValue(Object.assign(new Error('fleet k3s clusters are disabled'), { error_code: 'k8s_fleet_disabled' }))
  render(<PlatformK8sClusters />)
  expect(await screen.findByText('Kubernetes clusters are turned off')).toBeTruthy()
  expect(screen.queryByRole('button', { name: /create cluster/i })).toBeNull()
  expect(screen.queryByRole('alert')).toBeNull()
})

it('keeps the form and shows any other failure as an error', async () => {
  list.mockRejectedValue(new Error('controller unreachable'))
  render(<PlatformK8sClusters />)
  expect((await screen.findByRole('alert')).textContent).toContain('controller unreachable')
  expect(screen.getByRole('button', { name: /create cluster/i })).toBeTruthy()
  expect(screen.queryByText('Kubernetes clusters are turned off')).toBeNull()
})
