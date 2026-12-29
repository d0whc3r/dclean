import type {
  AppState,
  Candidate,
  Grafted,
  ImportedScan,
  InstalledApp,
  Job,
  JobRequest,
  TreeEntry,
} from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
} from '@tanstack/react-router'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, vi } from 'vitest'

import { cleanupSearch, duplicatesSearch, explorerSearch } from '@/lib/links'
import { stateQuery } from '@/lib/section-queries'

import { Explorer } from './Explorer'

/** The Explorer tests: the HTTP API of `dclean web` as a fetch stub, and the view in a router. */

export const ROOT = '/home/u/w'

export function entry(node: number, name: string, extra: Partial<TreeEntry> = {}): TreeEntry {
  return {
    node,
    name,
    size: 1024 ** 2 * (10 - node),
    is_dir: true,
    descendants: 1,
    cleanable_bytes: 0,
    ecosystem: null,
    files: 1,
    newest_mtime: null,
    ...extra,
  }
}

export function candidate(path: string, extra: Partial<Candidate> = {}): Candidate {
  return {
    path,
    size: 1024 ** 2,
    logical_bytes: 1024 ** 2,
    reclaimable_bytes: 1024 ** 2,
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
    guard: { kind: 'clear' },
    ...extra,
  }
}

function app(path: string): InstalledApp {
  return {
    id: 'com.example.Fixture',
    name: 'Fixture App',
    version: '1.0.0',
    path,
    source: 'bundle',
    package: null,
    scope: 'user',
  }
}

/** The folder of the tests: two projects, a guarded project, an app bundle, and a file. */
export const CHILDREN: TreeEntry[] = [
  entry(1, 'web', { cleanable_bytes: 2 * 1024 ** 2 }),
  entry(2, 'api', { cleanable_bytes: 1024 ** 2 }),
  entry(3, 'repo', { cleanable_bytes: 1024 ** 2 }),
  entry(4, 'Fixture App.app'),
  entry(5, 'notes.txt', { is_dir: false, descendants: 0 }),
]

export const CANDIDATES: Candidate[] = [
  candidate(`${ROOT}/web/node_modules`),
  candidate(`${ROOT}/web/packages/ui/node_modules`, { project: `${ROOT}/web/packages/ui` }),
  candidate(`${ROOT}/api/target`, {
    rule_id: 'cargo',
    rule_name: 'Rust (Cargo)',
    ecosystem: 'rust',
    safety: 'caution',
    marker: 'Cargo.toml',
    clean_cmd: 'cargo clean',
  }),
  candidate(`${ROOT}/repo/dist`, {
    rule_name: 'Build output',
    guard: { kind: 'tracked', count: 3, examples: ['dist/a.js'] },
  }),
]

function state(imported: ImportedScan | null, grafted: Grafted | null = null): AppState {
  return {
    version: '0.6.1',
    root: ROOT,
    scanning: false,
    summary: {
      total_bytes: 50 * 1024 ** 2,
      entries: 6,
      unreadable: 0,
      unreadable_paths: [],
      cleanable_bytes: 4 * 1024 ** 2,
      candidates: CANDIDATES.length,
      duration_ms: 0,
    },
    error: null,
    outcome: 'finished',
    imported,
    grafted,
  }
}

/** One request to the HTTP API: the operation and its JSON body. */
export interface Call {
  op: string
  body: Record<string, unknown>
}

export type Answer = (body: Record<string, unknown>) => unknown

/** The answer of the app to a refused call: an AppError with `message`. */
export function failure(message: string): Answer {
  return () => new Response(JSON.stringify({ message }), { status: 500 })
}

/** Answers each operation of the HTTP API from `answers`, or with null, and records the calls. */
function stubApi(answers: Record<string, Answer>): Call[] {
  const calls: Call[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>((url, init) => {
      const op = (url instanceof Request ? url.url : url.toString()).replace('/api/', '')
      const text = typeof init?.body === 'string' ? init.body : '{}'
      // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the client sends an object
      const body = JSON.parse(text) as Record<string, unknown>
      calls.push({ op, body })
      const answer = answers[op]?.(body)
      if (answer instanceof Promise) {
        // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- an answer that waits
        return answer as Promise<Response>
      }
      return Promise.resolve(
        answer instanceof Response ? answer : new Response(JSON.stringify(answer ?? null)),
      )
    }),
  )
  return calls
}

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function pathSearch(search: Record<string, unknown>) {
  return typeof search.path === 'string' ? { path: search.path } : {}
}

/** `value`, or a failure that names `what` when it is missing. */
export function must<T>(value: T | null | undefined, what: string): T {
  if (value === null || value === undefined) {
    throw new Error(`no ${what}`)
  }
  return value
}

/** The names of the operations that the view called, in order. */
export function ops(calls: Call[]): string[] {
  return calls.map((call) => call.op)
}

/** The bodies of the calls of `op`. */
export function bodies(calls: Call[], op: string): Record<string, unknown>[] {
  return calls.filter((call) => call.op === op).map((call) => call.body)
}

export function table(host: HTMLElement): HTMLElement {
  return must(host.querySelector<HTMLElement>('[role="table"]'), 'table')
}

/** The same answer to each request. */
function fixed(value: unknown): Answer {
  return () => value
}

/** The jobs of a `start_jobs` request: queued, or failed for a path of `failed`. */
function jobs(body: Record<string, unknown>, failed: readonly string[]): Job[] {
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- the client sends JobRequest[]
  const requests = body.items as JobRequest[]
  return requests.map((request, index) => ({
    id: index + 1,
    path: request.path,
    action: request.action,
    state: failed.includes(request.path) ? 'failed' : 'queued',
    freed_bytes: 0,
    error: null,
    output: [],
  }))
}

/**
 * The Explorer of the scan root, in a router that also has the sections its actions open. A job
 * of a path of `failed` is not queued. `at` opens another URL, such as a link with a path,
 * `answers` adds or replaces the answers of the API, and `grafted` is the folder that the scan
 * copied; the caller then waits for what it needs.
 */
export async function renderExplorer(
  imported: ImportedScan | null = null,
  failed: readonly string[] = [],
  {
    at,
    answers = {},
    grafted = null,
  }: { at?: string; answers?: Record<string, Answer>; grafted?: Grafted | null } = {},
) {
  const calls = stubApi({
    get_state: fixed(state(imported, grafted)),
    list_children: fixed(CHILDREN),
    node_path: fixed([{ node: 0, name: ROOT }]),
    list_candidates: fixed(imported === null ? CANDIDATES : []),
    list_caches: fixed([]),
    list_apps: fixed([app(`${ROOT}/Fixture App.app`)]),
    list_jobs: fixed([]),
    start_jobs: (body) => jobs(body, failed),
    exclude_paths: fixed({ kind: 'ignore', added: [], epoch: 1 }),
    measure_selection: fixed({
      count: 1,
      size: 1024 ** 2,
      logical_bytes: 1024 ** 2,
      reclaimable_bytes: 1024 ** 2,
      estimated: false,
      size_notes: [],
      free: { volumes: [], left_out: [] },
    }),
    ...answers,
  })
  const root = createRootRoute()
  const page = (path: string, validateSearch: (search: Record<string, unknown>) => object) =>
    createRoute({ getParentRoute: () => root, path, validateSearch, component: () => null })
  const explorer = createRoute({
    getParentRoute: () => root,
    path: '/explorer',
    validateSearch: explorerSearch,
    component: Explorer,
  })
  const router = createRouter({
    routeTree: root.addChildren([
      explorer,
      page('/cleanup', cleanupSearch),
      page('/apps', pathSearch),
      page('/caches', pathSearch),
      page('/duplicates', duplicatesSearch),
    ]),
    history: createMemoryHistory({ initialEntries: [at ?? '/explorer'] }),
  })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  client.setQueryData(stateQuery.queryKey, state(imported, grafted))
  const host = document.createElement('div')
  document.body.append(host)
  await act(async () => {
    createRoot(host).render(
      <QueryClientProvider client={client}>
        <RouterProvider router={router} />
      </QueryClientProvider>,
    )
    await router.load()
  })
  if (at !== undefined) {
    return { host, calls, router, client }
  }
  await vi.waitFor(() => expect(host.querySelector('[role="row"][data-index]')).not.toBeNull())
  // The candidates arrive after the folder.
  if (imported === null) {
    await vi.waitFor(() => expect(host.textContent).toContain('Rust (Cargo)'))
  }
  return { host, calls, router, client }
}

/** The grid row of `name`. */
export function row(host: HTMLElement, name: string): HTMLElement {
  const found = [...host.querySelectorAll<HTMLElement>('[role="row"][data-index]')].find(
    // The first title in the name cell is the name; folded findings can follow it.
    (r) => r.querySelector('[role="cell"]:nth-child(2) [title]')?.textContent === name,
  )
  if (found === undefined) {
    throw new Error(`no row ${name}`)
  }
  return found
}

/** The open menu, after it renders. */
export function openMenu(): Promise<HTMLElement> {
  return vi.waitFor(() => must(document.querySelector<HTMLElement>('[role="menu"]'), 'menu'))
}

/** The items of `menu`: the accessible name of each, and whether it is off. */
export function items(menu: HTMLElement): { name: string; off: boolean }[] {
  return [...menu.querySelectorAll<HTMLElement>('[role="menuitem"]')].map((item) => ({
    name: item.getAttribute('aria-label') ?? item.textContent.trim(),
    off: item.getAttribute('aria-disabled') === 'true' || Object.hasOwn(item.dataset, 'disabled'),
  }))
}

export function names(menu: HTMLElement): string[] {
  return items(menu).map((item) => item.name)
}

export async function act$(action: () => void) {
  await act(async () => {
    action()
    await Promise.resolve()
  })
}

export function rightClick(target: Element) {
  return act$(() => {
    target.dispatchEvent(
      new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: 10, clientY: 10 }),
    )
  })
}

/** The button with the text or the accessible name `name` in `scope`. */
export function button(scope: ParentNode, name: string): HTMLButtonElement {
  const found = [...scope.querySelectorAll<HTMLButtonElement>('button')].find(
    (b) => b.getAttribute('aria-label') === name || b.textContent.trim() === name,
  )
  if (found === undefined) {
    throw new Error(`no button ${name}`)
  }
  return found
}
