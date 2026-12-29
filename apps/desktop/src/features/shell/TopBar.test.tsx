// @vitest-environment happy-dom
import type { AppState } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, type ReactNode } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { TopBar } from './TopBar'

vi.mock('@dclean/api', () => ({
  hasFolderDialog: () => false,
  api: {
    startScan: vi.fn(() => Promise.resolve(null)),
    cancelScan: vi.fn(() => Promise.resolve(null)),
    scanRoots: vi.fn(() => Promise.resolve([])),
    listJobs: vi.fn(() => Promise.resolve([])),
    diskUsage: vi.fn(() =>
      Promise.resolve({
        total_bytes: 0,
        used_bytes: 0,
        free_bytes: 0,
        mount: '/',
        local_snapshots: null,
      }),
    ),
    trashStatus: vi.fn(() => Promise.resolve({ size: 0, items: 0, accessible: true })),
    listCandidates: vi.fn(() => Promise.resolve([])),
    listCaches: vi.fn(() => Promise.resolve([])),
  },
}))

vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, ...props }: { children?: ReactNode; to?: string }) => (
    <a href={props.to ?? '/'} {...props}>
      {children}
    </a>
  ),
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let mounted: Root | null = null

afterEach(() => {
  act(() => mounted?.unmount())
  mounted = null
  document.body.innerHTML = ''
  document.title = 'dclean'
})

function state(version: string): AppState {
  return {
    version,
    root: '/home/u',
    scanning: false,
    summary: null,
    error: null,
    outcome: null,
    imported: null,
    grafted: null,
  }
}

describe('TopBar version visibility', () => {
  it('shows the running version next to the wordmark and sets the document title', () => {
    const client = new QueryClient()
    const host = document.createElement('div')
    document.body.append(host)
    mounted = createRoot(host)
    act(() => {
      mounted?.render(
        <QueryClientProvider client={client}>
          <TopBar state={state('0.6.1')} progress={null} />
        </QueryClientProvider>,
      )
    })

    const link = document.querySelector('header a[aria-label="dclean overview"]')
    expect(link?.textContent).toContain('dclean')
    expect(link?.textContent).toContain('v0.6.1')
    expect(document.title).toBe('dclean v0.6.1')
  })
})
