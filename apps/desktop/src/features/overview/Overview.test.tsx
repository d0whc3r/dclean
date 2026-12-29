// @vitest-environment happy-dom
import type { AppState } from '@dclean/api'
import { act, createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { Overview } from './Overview'

const overview = vi.hoisted(() => ({ state: undefined as AppState | undefined }))
vi.mock('./queries', () => ({
  useOverview: () => ({
    state: overview.state,
    candidates: [],
    caches: [],
    disk: undefined,
    trash: undefined,
    session: { activeJobs: 0, reclaimingBytes: 0, freedBytes: 0, trashedBytes: 0 },
    alerts: undefined,
    experiments: undefined,
  }),
}))
vi.mock('@/features/shell/NoScan', () => ({
  NoScan: () => 'no scan',
  SectionPending: () => 'pending',
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

afterEach(() => {
  document.body.replaceChildren()
})

describe('Overview', () => {
  it('shows no scan while a scan runs', async () => {
    // The summary of the cached tree, which has no candidate.
    overview.state = {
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
    const host = document.createElement('div')
    document.body.append(host)
    await act(async () => {
      createRoot(host).render(createElement(Overview))
      await Promise.resolve()
    })

    expect(host.textContent).toBe('no scan')
  })
})
