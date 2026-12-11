import type { Analysis as Data, Candidate, ScanDiff } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from '@tanstack/react-router'
import { act, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { vi } from 'vitest'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

export const MIB = 1024 * 1024

export const DATA: Data = {
  freed_bytes: 700 * MIB,
  cleanups: 3,
  failures: 5,
  by_day: [
    {
      day: '2026-11-27',
      freed_bytes: 500 * MIB,
      trashed_bytes: 400 * MIB,
      command_bytes: 100 * MIB,
      cleanups: 1,
      failures: 0,
    },
    {
      day: '2026-11-29',
      freed_bytes: 200 * MIB,
      trashed_bytes: 0,
      command_bytes: 0,
      cleanups: 1,
      failures: 5,
    },
  ],
  by_ecosystem: [{ key: 'js', freed_bytes: 700 * MIB, cleanups: 3, failures: 1 }],
  by_project: [{ key: '/src/web', freed_bytes: 700 * MIB, cleanups: 3, failures: 1 }],
  failing_rules: [
    { rule_id: 'flaky', failures: 2, cleanups: 3, last_error: 'busy', last_path: '/src/web/x' },
    {
      rule_id: 'cargo',
      failures: 3,
      cleanups: 4,
      last_error: 'Permission denied',
      last_path: '/src/app/target',
    },
  ],
  regrowth: [
    {
      project: '/src/web',
      rule_id: 'node',
      ecosystem: 'js',
      cleaned_at: '2026-11-29T00:00:00Z',
      freed_bytes: 700 * MIB,
      scanned_at: '2026-12-01T00:00:00Z',
      cleanable_bytes: 300 * MIB,
    },
  ],
  stale: [{ project: '/src/old', cleanable_bytes: 400 * MIB, days_unchanged: 90 }],
  stale_experiments: [],
  // Ranked by dclean-app: the largest bytes first, then the failing rules.
  recommendations: [
    { kind: 'stale', subject: '/src/old', bytes: 400 * MIB, count: 90 },
    { kind: 'regrowing', subject: '/src/web', bytes: 300 * MIB, count: 0 },
    { kind: 'failing', subject: 'cargo', bytes: 0, count: 3 },
  ],
  ecosystems: ['js', 'rust'],
  rule_ids: ['cargo', 'flaky', 'node'],
}

export const EMPTY_DATA: Data = {
  ...DATA,
  freed_bytes: 0,
  cleanups: 0,
  failures: 0,
  by_day: [],
  by_ecosystem: [],
  by_project: [],
  failing_rules: [],
  regrowth: [],
  stale: [],
  stale_experiments: [],
  recommendations: [],
}

const delta = (current: number, previous: number) => ({
  current,
  previous,
  change: current - previous,
  percent: previous > 0 ? ((current - previous) * 100) / previous : null,
})

export const DIFF: ScanDiff = {
  root: '/src',
  current_at: '2026-12-08T10:00:00Z',
  previous_at: '2026-12-01T10:00:00Z',
  reason: null,
  caution: null,
  total: delta(2000 * MIB, 1950 * MIB),
  cleanable: delta(1000 * MIB, 950 * MIB),
  by_ecosystem: [
    { key: 'rust', status: 'grown', delta: delta(600 * MIB, 500 * MIB) },
    { key: 'js', status: 'reduced', delta: delta(300 * MIB, 350 * MIB) },
  ],
  by_project: [
    { key: '/src/app', status: 'grown', delta: delta(600 * MIB, 500 * MIB) },
    { key: '/src/web', status: 'reduced', delta: delta(300 * MIB, 350 * MIB) },
  ],
}

export const NO_DIFF: ScanDiff = {
  ...DIFF,
  current_at: null,
  previous_at: null,
  reason: 'No scan of this folder yet.',
  total: null,
  cleanable: null,
  by_ecosystem: [],
  by_project: [],
}

function candidate(
  path: string,
  rule: [string, string, string],
  safety: Candidate['safety'],
  bytes: number,
): Candidate {
  const [rule_id, rule_name, ecosystem] = rule
  return {
    path,
    size: bytes,
    logical_bytes: bytes,
    reclaimable_bytes: bytes,
    estimated: false,
    size_notes: [],
    rule_id,
    rule_name,
    ecosystem,
    safety,
    marker: null,
    clean_cmd: null,
    docs_url: null,
    items: [],
    restore: '',
    report_only: false,
    project: path.startsWith('/src/') ? path.split('/').slice(0, 3).join('/') : null,
    group: {
      key: path.replace(/\/[^/]+$/u, ''),
      name: '',
      source: 'folder',
      checkout: null,
      reason: null,
    },
    guard: null,
  }
}

export const CANDIDATES: Candidate[] = [
  candidate('/src/app/target', ['cargo', 'Cargo target', 'rust'], 'safe', 600 * MIB),
  candidate('/src/web/node_modules', ['node', 'node_modules', 'js'], 'caution', 300 * MIB),
]
export const CACHES: Candidate[] = [
  candidate('/home/me/.npm', ['npm-cache', 'npm cache', 'js'], 'dangerous', 100 * MIB),
]

export interface Api {
  analysis?: Data
  diff?: ScanDiff
  candidates?: Candidate[]
  caches?: Candidate[]
}

/** Stubs the HTTP transport with `api`, and returns the bodies of each command. */
export function stubApi(api: Api = {}): { calls: [string, string][] } {
  const calls: [string, string][] = []
  const replies: Record<string, unknown> = {
    analysis: api.analysis ?? DATA,
    scan_diff: api.diff ?? DIFF,
    list_candidates: api.candidates ?? CANDIDATES,
    list_caches: api.caches ?? CACHES,
    start_scan: null,
  }
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>((url, init) => {
      const command = (typeof url === 'string' ? url : '').replace('/api/', '')
      calls.push([command, typeof init?.body === 'string' ? init.body : ''])
      return Promise.resolve(new Response(JSON.stringify(replies[command] ?? null)))
    }),
  )
  return { calls }
}

export async function settle() {
  await act(async () => {
    await new Promise((resolve) => {
      setTimeout(resolve, 20)
    })
  })
}

/** Renders `ui` in a router and a query client, and waits for the reads. */
export async function render(ui: () => ReactNode) {
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  const router = createRouter({
    routeTree: createRootRoute({ component: ui }),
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
  await settle()
  return {
    host,
    hrefs: () => [...host.querySelectorAll('a')].map((a) => a.getAttribute('href')),
    unmount: () => {
      act(() => root.unmount())
      host.remove()
    },
  }
}

export function click(element: Element | null | undefined) {
  if (!(element instanceof HTMLElement)) {
    throw new TypeError('no element to click')
  }
  act(() => element.click())
}

/** Picks `option` in the filter select named `label`. */
export async function pick(host: HTMLElement, label: string, option: string) {
  click(host.querySelector(`[role="combobox"][aria-label="${label}"]`))
  await settle()
  click([...document.querySelectorAll('[role="option"]')].find((o) => o.textContent === option))
  await settle()
}

/** The panel whose question is `question`. */
export function panel(host: HTMLElement, question: string): HTMLElement {
  const found = [...host.querySelectorAll('[data-slot="card"]')].find((card) =>
    card.textContent.startsWith(question),
  )
  if (!(found instanceof HTMLElement)) {
    throw new TypeError(`no panel ${question}`)
  }
  return found
}
