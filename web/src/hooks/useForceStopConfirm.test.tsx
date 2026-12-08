// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { useForceRebootConfirm } from './useForceStopConfirm'

function Harness({ run }: { run: () => void }) {
  const [ask, dialog] = useForceRebootConfirm()
  return (
    <>
      <button type="button" onClick={() => ask("'web-1'", run)}>
        open
      </button>
      {dialog}
    </>
  )
}

describe('useForceRebootConfirm', () => {
  afterEach(cleanup)

  it('runs the reboot only after it is confirmed', () => {
    const run = vi.fn()
    render(<Harness run={run} />)

    fireEvent.click(screen.getByText('open'))
    expect(screen.getByText(/'web-1' will be reset immediately/)).toBeTruthy()
    expect(run).not.toHaveBeenCalled()

    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(run).not.toHaveBeenCalled()

    fireEvent.click(screen.getByText('open'))
    fireEvent.click(screen.getByRole('button', { name: 'Force Reboot' }))
    expect(run).toHaveBeenCalledTimes(1)
  })
})
