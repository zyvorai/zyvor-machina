// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, render, screen, waitFor, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import MissionControlMachines from './MissionControlMachines'
import { useApps } from './useApps'

vi.mock('../../../api/k8s', () => ({ getK8sDeployments: vi.fn() }))
import { getK8sDeployments } from '../../../api/k8s'

afterEach(() => { cleanup(); vi.clearAllMocks() })

const host = (id: string, extra = {}) => ({ id, hostname: id, state: 'online', cpu_percent: 10, memory_used_mib: 1024, memory_total_mib: 4096, ...extra })
const base = { vms: [] as unknown[], capacity: null, loading: false, error: null, notConfigured: false, unprotected: 0, needsAttention: 0, updatedAt: null }

const show = (state: object) => {
  vi.mocked(getK8sDeployments).mockResolvedValue({
    items: [{ metadata: { name: 'website', namespace: 'website' }, spec: { replicas: 1 }, status: { readyReplicas: 1 } }],
  } as never)
  function Harness() {
    return <MissionControlMachines state={{ ...base, ...state } as never} apps={useApps()} />
  }
  return render(<MemoryRouter><Harness /></MemoryRouter>)
}

describe('MissionControlMachines', () => {
  it('names the apps and VMs on a lone machine', async () => {
    show({ hosts: [host('h1')], vms: [{ id: 'v1', name: 'db', host_id: 'h1', observed_state: 'stopped' }] })
    const card = screen.getByRole('article', { name: 'h1, Online' })
    await waitFor(() => expect(within(card).getByText(/website\/website 1\/1/)).toBeTruthy())
    expect(within(card).getByRole('link', { name: /db\s*\(stopped\)/ }).getAttribute('href')).toBe('/platform/vms/v1')
  })
  it('keeps apps off the host cards when there are several machines', async () => {
    show({ hosts: [host('h1'), host('h2', { state: 'offline' })] })
    const apps = await screen.findByRole('article', { name: 'Apps' })
    expect(within(apps).getByText(/website\/website/)).toBeTruthy()
    expect(within(screen.getByRole('article', { name: 'h1, Online' })).queryByText(/website/)).toBeNull()
    expect(screen.getByRole('article', { name: 'h2, Offline' })).toBeTruthy()
  })
  it('offers a retry when the controller is unreachable', () => {
    show({ hosts: [], error: 'down' })
    expect(screen.getByText('Control plane unreachable')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Retry inventory' })).toBeTruthy()
  })
})
