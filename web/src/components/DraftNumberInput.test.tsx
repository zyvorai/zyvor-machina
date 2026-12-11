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

  it('only passes zero on when allowZero is set', () => {
    function Zero({ allow }: { allow?: boolean }) {
      const [n, setN] = useState(64)
      return (
        <>
          <DraftNumberInput aria-label="z" value={n} onValue={setN} allowZero={allow} />
          <output data-testid="zout">{n}</output>
        </>
      )
    }
    const { unmount } = render(<Zero />)
    fireEvent.change(screen.getByLabelText('z'), { target: { value: '0' } })
    expect(screen.getByTestId('zout').textContent).toBe('64')
    unmount()
    render(<Zero allow />)
    fireEvent.change(screen.getByLabelText('z'), { target: { value: '0' } })
    expect(screen.getByTestId('zout').textContent).toBe('0')
  })

  it('does not rewrite the draft while typing when the parent clamps', () => {
    function Clamped() {
      const [n, setN] = useState(600)
      return (
        <>
          <DraftNumberInput aria-label="c" value={n} onValue={(v) => setN(Math.max(10, v))} />
          <output data-testid="cout">{n}</output>
        </>
      )
    }
    render(<Clamped />)
    const input = screen.getByLabelText('c') as HTMLInputElement
    fireEvent.focus(input)
    fireEvent.change(input, { target: { value: '3' } })
    expect(input.value).toBe('3')
    expect(screen.getByTestId('cout').textContent).toBe('10')
    fireEvent.change(input, { target: { value: '300' } })
    expect(input.value).toBe('300')
    fireEvent.blur(input)
    expect(input.value).toBe('300')
  })
})
