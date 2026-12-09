// @vitest-environment happy-dom
import type { Candidate, ScanProgress } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { scanProgressQuery } from '@/lib/scan-events'

import { PartialResults } from './PartialResults'

vi.mock('@dclean/api', () => ({ api: {} }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function candidate(path: string, size: number): Candidate {
  return {
    path,
    size,
    logical_bytes: size,
    reclaimable_bytes: size,
    estimated: false,
    size_notes: [],
    rule_id: 'node',
    rule_name: 'Node.js',
    ecosystem: 'js',
    safety: 'safe',
    marker: 'package.json',
    clean_cmd: null,
    docs_url: null,
    items: [],
    restore: 'npm install',
    report_only: false,
    project: path.replace(/\/[^/]+$/u, ''),
    group: {
      key: path.replace(/\/[^/]+$/u, ''),
      name: '',
      source: 'marker',
      checkout: null,
      reason: null,
    },
    guard: null,
  }
}

function render(candidates: Candidate[], progress: ScanProgress | null) {
  const client = new QueryClient()
  client.setQueryData(scanProgressQuery.queryKey, progress)
  const host = document.createElement('div')
  document.body.append(host)
  act(() => {
    createRoot(host).render(
      <QueryClientProvider client={client}>
        <PartialResults candidates={candidates} />
      </QueryClientProvider>,
    )
  })
}

afterEach(() => {
  document.body.innerHTML = ''
})

describe('PartialResults', () => {
  it('shows the previews read-only with the partial label and the unreadable count', () => {
    render(
      [
        candidate('/home/u/a/node_modules', 2 * 1024 ** 2),
        candidate('/home/u/b/node_modules', 1024 ** 2),
      ],
      {
        phase: 'tree',
        elapsed_ms: 1000,
        entries_per_sec: 10,
        entries: 10,
        bytes: 100,
        current: '/home/u/b',
        unreadable: 3,
        candidates: 2,
        cleanable_bytes: 3 * 1024 ** 2,
        done: 0,
        total: 0,
      },
    )
    const text = document.body.textContent ?? ''
    expect(text).toContain('2 candidates so far, 3.0 MiB (partial), 3 unreadable')
    expect(text).toContain(
      'Partial: the scan is still running. Totals are not final. Cleaning unlocks when the scan ends.',
    )
    expect(text).toContain('/home/u/a/node_modules')
    expect(document.querySelectorAll('tbody tr')).toHaveLength(2)
    expect(
      document.querySelectorAll('button, input[type="checkbox"], [role="checkbox"]'),
    ).toHaveLength(0)
  })

  it('says that nothing is found yet before the first preview', () => {
    render([], null)
    const text = document.body.textContent ?? ''
    expect(text).toContain('0 candidates so far')
    expect(text).toContain('0 unreadable')
    expect(text).toContain('No build artifacts found yet.')
  })
})
