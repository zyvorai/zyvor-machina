// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

/**
 * What a snapshot revert does to a running VM, for the confirmation dialogs.
 *
 * libvirt puts the VM back in the state the snapshot was taken in: a snapshot with memory
 * (`running`, `paused`) resumes there, while a disk-only one (`shutoff`, `disk-snapshot`) leaves
 * the VM powered off. Without the snapshot's state the outcome is not known, so say that.
 * Returns an empty string when the VM is known to be off already.
 */
export function revertPowerNote(vmState: string | undefined, snapshotState: string | undefined): string {
  if (vmState !== undefined && vmState !== 'running' && vmState !== 'paused') return ''
  const snap = snapshotState?.toLowerCase()
  if (snap === 'running' || snap === 'paused') return ''
  const unknownVm = vmState === undefined
  if (snap === undefined || snap === '') {
    return unknownVm
      ? ' A running VM may be powered off by the revert. Start it again afterwards if it is.'
      : ' The VM may be powered off by the revert. Start it again afterwards if it is.'
  }
  return `${unknownVm ? ' If the VM is running, it' : ' The VM'} is powered off by the revert. Start it again afterwards; a VM the controller keeps running is started for you.`
}
