// @vitest-environment happy-dom
import type { Analysis as Data, ScanDiff } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from '@tanstack/react-router'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'

import { Analysis } from './Analysis'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const MIB = 1024 * 1024

function click(element: Element | null | undefined) {
  if (!(element instanceof HTMLElement)) {
    throw new TypeError('no result filter')
  }
  act(() => element.click())
}

const DATA: Data = {
  freed_bytes: 700 * MIB,
  cleanups: 3,
  failures: 1,
  by_day: [
    { day: '2026-11-27', freed_bytes: 500 * MIB, trashed_bytes: 0, cleanups: 1, failures: 0 },
    { day: '2026-11-29', freed_bytes: 200 * MIB, trashed_bytes: 0, cleanups: 1, failures: 0 },
  ],
  by_ecosystem: [{ key: 'js', freed_bytes: 700 * MIB, cleanups: 3, failures: 1 }],
  by_project: [{ key: '/src/web', freed_bytes: 700 * MIB, cleanups: 3, failures: 1 }],
  failing_rules: [
    { rule_id: 'node', failures: 1, cleanups: 3, last_error: 'busy', last_path: '/src/web/x' },
  ],
  regrowth: [
    {
      project: '/src/web',
      cleaned_at: '2026-11-29T00:00:00Z',
      freed_bytes: 700 * MIB,
      scanned_at: '2026-12-01T00:00:00Z',
      cleanable_bytes: 300 * MIB,
    },
  ],
  stale: [{ project: '/src/old', cleanable_bytes: 400 * MIB, days_unchanged: 90 }],
  recommendations: [
    { kind: 'regrowing', subject: '/src/web', bytes: 300 * MIB, count: 0 },
    { kind: 'stale', subject: '/src/old', bytes: 400 * MIB, count: 90 },
  ],
  ecosystems: ['js'],
  rule_ids: ['node'],
}

const NO_DIFF: ScanDiff = {
  root: '/src',
  current_at: null,
  previous_at: null,
  reason: 'No scan of this folder yet.',
  caution: null,
  total: null,
  cleanable: null,
  by_ecosystem: [],
  by_project: [],
}

afterEach(() => vi.unstubAllGlobals())

async function settle() {
  await act(async () => {
    await new Promise((resolve) => {
      setTimeout(resolve, 20)
    })
  })
}

it('shows each metric with a text equivalent and sends the filters', async () => {
  const bodies: string[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>((url, init) => {
      if (url === '/api/scan_diff') {
        return Promise.resolve(new Response(JSON.stringify(NO_DIFF)))
      }
      bodies.push(typeof init?.body === 'string' ? init.body : '')
      return Promise.resolve(new Response(JSON.stringify(DATA)))
    }),
  )
  const errors = vi.spyOn(console, 'error')
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  const router = createRouter({
    routeTree: createRootRoute({ component: Analysis }),
    history: createMemoryHistory({ initialEntries: ['/analysis'] }),
  })
  await act(async () => {
    root.render(
      <QueryClientProvider client={new QueryClient()}>
        <RouterProvider router={router} />
      </QueryClientProvider>,
    )
    await router.load()
  })
  await settle()
  // The panel of the scan comparison loads after the metrics.
  await settle()

  const text = host.textContent
  expect(text).toContain('700.0 MiB freed by 3 cleanups')
  expect(text).toContain('The most space, 500.0 MiB, was freed on 2026-11-27.')
  expect(text).toContain('Freed by ecosystem: JavaScript 700.0 MiB.')
  expect(text).toContain('regrew 300.0 MiB after its last clean')
  expect(text).toContain('did not change for 90 days')
  expect(text).toContain('No scan of this folder yet.')
  expect(host.querySelectorAll('table caption')).toHaveLength(6)
  expect(host.querySelector('svg')).not.toBeNull()
  const hrefs = [...host.querySelectorAll('a')].map((a) => a.getAttribute('href'))
  expect(hrefs).toContain('/cleanup?project=%2Fsrc%2Fold')
  expect(hrefs).toContain('/cleanup?ecosystem=js')
  expect(hrefs).toContain('/rules?q=node')
  expect(hrefs).toContain('/history?q=node&failed=true')

  click(host.querySelector('[role="combobox"][aria-label="Result"]'))
  await settle()
  click([...document.querySelectorAll('[role="option"]')].find((o) => o.textContent === 'Failed'))
  await settle()

  expect(bodies.at(-1)).toContain('"ok":false')
  expect(errors).not.toHaveBeenCalled()
  act(() => root.unmount())
})
