// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

import { useState } from 'react'
import { describe, expect, it } from 'vitest'
import { fireEvent, render, screen } from '@testing-library/react'
import DraftNumberInput from './DraftNumberInput'

function Harness() {
  const [n, setN] = useState(2048)
  return (
    <>
      <DraftNumberInput aria-label="mem" value={n} onValue={setN} />
      <output data-testid="out">{n}</output>
    </>
  )
}

describe('DraftNumberInput', () => {
  it('can be emptied while typing and keeps the last good value', () => {
    render(<Harness />)
    const input = screen.getByLabelText('mem') as HTMLInputElement
    fireEvent.change(input, { target: { value: '' } })
    expect(input.value).toBe('')
    expect(screen.getByTestId('out').textContent).toBe('2048')
    fireEvent.change(input, { target: { value: '4096' } })
    expect(screen.getByTestId('out').textContent).toBe('4096')
    fireEvent.change(input, { target: { value: '' } })
    fireEvent.blur(input)
    expect(input.value).toBe('4096')
  })
})
