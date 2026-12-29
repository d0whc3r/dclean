// @vitest-environment happy-dom
import type { AppState } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { stateQuery } from '@/lib/section-queries'

import { Cleanup } from './Cleanup'

const api = vi.hoisted(() => ({ getState: vi.fn(), listCandidates: vi.fn() }))
vi.mock('@dclean/api', () => ({ api, ApiError: class extends Error {} }))
vi.mock('@tanstack/react-router', () => ({ useSearch: () => ({}), useNavigate: () => vi.fn() }))
vi.mock('./linked', () => ({ useLinkedFilter: () => {} }))
vi.mock('./Workspace', () => ({ Workspace: () => 'workspace' }))
vi.mock('./CleanupTabs', () => ({ CleanupTabs: () => 'tabs' }))
vi.mock('@/features/shell/NoScan', () => ({
  NoScan: () => 'no scan',
  SectionPending: () => 'pending',
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

afterEach(() => {
  document.body.replaceChildren()
})

describe('Cleanup', () => {
  it('shows no scan while a scan runs', async () => {
    // The summary of the cached tree, which has no candidate.
    const state: AppState = {
      version: '0.6.1',
      root: '/home/u',
      scanning: true,
      summary: {
        total_bytes: 4096,
        entries: 3,
        unreadable: 0,
        unreadable_paths: [],
        cleanable_bytes: 0,
        candidates: 0,
        duration_ms: 0,
      },
      error: null,
      outcome: null,
      imported: { root: '/home/u', scanned_at: '2026-12-07T10:00:00Z', cached: true },
    }
    api.getState.mockResolvedValue(state)
    api.listCandidates.mockResolvedValue([])
    const client = new QueryClient()
    client.setQueryData(stateQuery.queryKey, state)
    client.setQueryData(['candidates'], [])
    const host = document.createElement('div')
    document.body.append(host)
    await act(async () => {
      createRoot(host).render(
        createElement(QueryClientProvider, { client }, createElement(Cleanup)),
      )
      await Promise.resolve()
    })

    expect(host.textContent).toBe('no scan')
  })
})
