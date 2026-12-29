// @vitest-environment happy-dom
import type { AppState } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { stateQuery } from '@/lib/section-queries'

import { NoScan } from './NoScan'

const startScan = vi.hoisted(() => vi.fn(() => Promise.resolve(null)))
vi.mock('@dclean/api', () => ({ api: { startScan, getState: vi.fn() } }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function render(state: AppState) {
  const client = new QueryClient()
  client.setQueryData(stateQuery.queryKey, state)
  const host = document.createElement('div')
  document.body.append(host)
  act(() => {
    createRoot(host).render(
      <QueryClientProvider client={client}>
        <NoScan />
      </QueryClientProvider>,
    )
  })
}

afterEach(() => {
  document.body.innerHTML = ''
  startScan.mockClear()
})

describe('NoScan', () => {
  it('shows a cancelled scan with a Scan again button and no candidates', async () => {
    render({
      version: '0.6.1',
      root: '/home/u',
      scanning: false,
      summary: null,
      error: null,
      outcome: 'cancelled',
      imported: null,
    })
    const text = document.body.textContent ?? ''
    expect(text).toContain('The scan was cancelled')
    expect(text).not.toContain('node_modules')
    const again = [...document.querySelectorAll('button')].find(
      (b) => b.textContent === 'Scan again',
    )
    expect(again).toBeDefined()
    act(() => {
      again?.click()
    })
    await vi.waitFor(() => expect(startScan).toHaveBeenCalledWith('/home/u'))
  })

  it('shows no scan yet before the first scan', () => {
    render({
      version: '0.6.1',
      root: '/home/u',
      scanning: false,
      summary: null,
      error: null,
      outcome: null,
      imported: null,
    })
    expect(document.body.textContent).toContain('No scan yet')
  })
})
