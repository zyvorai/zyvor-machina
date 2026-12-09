// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { describe, expect, it } from 'vitest'
import { revertPowerNote } from './snapshotRevert'

describe('revertPowerNote', () => {
  it('says a running VM is powered off by a disk-only snapshot', () => {
    expect(revertPowerNote('running', 'disk-snapshot')).toBe(
      ' The VM is powered off by the revert. Start it again afterwards; a VM the controller keeps running is started for you.',
    )
    expect(revertPowerNote('paused', 'shutoff')).toContain('powered off by the revert')
  })

  it('says nothing when the snapshot has memory, since the VM resumes', () => {
    expect(revertPowerNote('running', 'running')).toBe('')
    expect(revertPowerNote('running', 'paused')).toBe('')
  })

  it('says nothing when the VM is already off', () => {
    expect(revertPowerNote('shutoff', 'disk-snapshot')).toBe('')
    expect(revertPowerNote('shutoff', undefined)).toBe('')
  })

  it('hedges when the snapshot type is not known', () => {
    expect(revertPowerNote('running', undefined)).toContain('may be powered off')
  })

  it('does not claim the VM is running when its state is not known', () => {
    expect(revertPowerNote(undefined, 'disk-snapshot')).toBe(
      ' If the VM is running, it is powered off by the revert. Start it again afterwards; a VM the controller keeps running is started for you.',
    )
    expect(revertPowerNote(undefined, 'running')).toBe('')
  })
})
