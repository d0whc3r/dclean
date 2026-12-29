// @vitest-environment happy-dom
import type { AppState, Candidate, Job, TreeEntry } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { useFolder, useLinkedEntry } from '@/features/explorer/queries'
import { useOverview } from '@/features/overview/queries'
import { useJobEvents } from '@/lib/job-queries'
import { useScanEvents } from '@/lib/scan-events'

type Listener = (data: unknown) => void

/** What the core answers now; a job end replaces it. */
interface Backend {
  state: AppState
  candidates: Candidate[]
  caches: Candidate[]
  children: TreeEntry[]
}

const bus = vi.hoisted(() => new Map<string, Set<Listener>>())
const backend = vi.hoisted(() => {
  const holder: { now?: Backend } = {}
  return holder
})
const on = vi.hoisted(() => (type: string) => (callback: Listener) => {
  const listeners = bus.get(type) ?? new Set<Listener>()
  bus.set(type, listeners.add(callback))
  return () => listeners.delete(callback)
})
const api = vi.hoisted(() => {
  return {
    getState: () => Promise.resolve(backend.now?.state),
    listCandidates: () => Promise.resolve(backend.now?.candidates),
    listCaches: () => Promise.resolve(backend.now?.caches),
    listChildren: () => Promise.resolve(backend.now?.children),
    nodePath: () => Promise.resolve([{ node: 0, name: '/home/u' }]),
    entryAt: () => Promise.resolve(backend.now?.children[0]),
    listJobs: () => Promise.resolve([]),
    diskUsage: () => new Promise<never>(() => {}),
    trashStatus: () => new Promise<never>(() => {}),
    checkAlerts: () => new Promise<never>(() => {}),
    onJobUpdated: on('job_updated'),
    onStateUpdated: on('state_updated'),
    onScanProgress: on('scan_progress'),
    onScanFound: on('scan_found'),
    onScanEnded: on('scan_ended'),
  }
})
vi.mock('@dclean/api', () => ({ api, ApiError: class extends Error {} }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const KIB = 1024

function candidate(path: string, size: number): Candidate {
  // The views here read only the path and the size.
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion
  return { path, size } as Candidate
}

function entry(name: string, size: number): TreeEntry {
  return {
    node: 1,
    name,
    size,
    is_dir: true,
    descendants: 1,
    cleanable_bytes: 0,
    ecosystem: null,
    files: 1,
    newest_mtime: null,
  }
}

function stateWith(total: number, cleanable: number, candidates: number): AppState {
  return {
    version: '0.6.1',
    root: '/home/u',
    scanning: false,
    summary: {
      total_bytes: total,
      entries: 10,
      unreadable: 0,
      unreadable_paths: [],
      cleanable_bytes: cleanable,
      candidates,
      duration_ms: 1,
    },
    error: null,
    outcome: 'finished',
    imported: null,
  }
}

/** Before the job: two artifacts in `web`, one cache. */
const BEFORE: Backend = {
  state: stateWith(900 * KIB, 300 * KIB, 2),
  candidates: [
    candidate('/home/u/web/node_modules', 200 * KIB),
    candidate('/home/u/web/dist', 100 * KIB),
  ],
  caches: [candidate('/home/u/.cache/pip', 64 * KIB)],
  children: [entry('web', 600 * KIB)],
}

/** After the delete of `node_modules`, and a clean command that left 16 KiB of the cache. */
const AFTER: Backend = {
  state: stateWith(652 * KIB, 100 * KIB, 1),
  candidates: [candidate('/home/u/web/dist', 100 * KIB)],
  caches: [candidate('/home/u/.cache/pip', 16 * KIB)],
  children: [entry('web', 400 * KIB)],
}

const sum = (items: Candidate[] = []) => items.reduce((total, item) => total + item.size, 0)

/**
 * Every place that shows a size, as plain text, with the event hooks of the shell. The navigation
 * counts are the lengths of the candidates and the caches, as the tab bar reads them.
 */
function Probe() {
  useScanEvents()
  useJobEvents()
  const { state, candidates, caches } = useOverview()
  const folder = useFolder(0).children.data ?? []
  const linked = useLinkedEntry('/home/u/web').data
  return (
    <dl>
      <dt>cleanup</dt>
      <dd id="cleanup">{candidates?.map((c) => `${c.path}=${c.size}`).join(',')}</dd>
      <dt>caches</dt>
      <dd id="caches">{caches?.map((c) => `${c.path}=${c.size}`).join(',')}</dd>
      <dt>explorer</dt>
      <dd id="explorer">{folder.map((e) => `${e.name}=${e.size}`).join(',')}</dd>
      <dt>entry</dt>
      <dd id="entry">{linked?.size}</dd>
      <dt>overview</dt>
      <dd id="overview">{`${state?.summary?.total_bytes}/${sum(candidates)}/${sum(caches)}`}</dd>
      <dt>navigation</dt>
      <dd id="counts">{`${candidates?.length}/${caches?.length}`}</dd>
    </dl>
  )
}

async function render() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const host = document.createElement('div')
  document.body.append(host)
  await act(async () => {
    createRoot(host).render(
      <QueryClientProvider client={client}>
        <Probe />
      </QueryClientProvider>,
    )
    await Promise.resolve()
  })
}

/** Lets the queries answer and the views update. */
async function settle() {
  await act(async () => {
    await new Promise<void>((resolve) => {
      setTimeout(resolve, 20)
    })
  })
}

async function send(type: string, data: unknown) {
  act(() => {
    for (const listener of bus.get(type) ?? []) {
      listener(data)
    }
  })
  await settle()
}

const text = (id: string) => document.getElementById(id)?.textContent

function job(state: Job['state']): Job {
  const freed = state === 'done' ? 200 * KIB : 0
  return {
    id: 1,
    path: '/home/u/web/node_modules',
    action: 'delete',
    state,
    freed_bytes: freed,
    error: null,
    output: [],
  }
}

afterEach(() => {
  document.body.innerHTML = ''
  bus.clear()
})

/**
 * How the end of a job reaches the UI: Tauri delivers every event; a lagging SSE client of
 * `dclean web` loses the `job_updated` events and gets a `state_updated` snapshot in their place.
 */
const TRANSPORTS = {
  tauri: async () => {
    await send('job_updated', job('running'))
    await send('state_updated', AFTER.state)
    await send('job_updated', job('done'))
  },
  http: () => send('state_updated', AFTER.state),
}

describe.each(Object.entries(TRANSPORTS))('on the %s transport', (_, end) => {
  it('shows the new sizes everywhere when a job ends', async () => {
    backend.now = BEFORE
    await render()
    await settle()
    await send('state_updated', BEFORE.state)
    expect(text('cleanup')).toBe('/home/u/web/node_modules=204800,/home/u/web/dist=102400')
    expect(text('explorer')).toBe('web=614400')
    expect(text('counts')).toBe('2/1')

    backend.now = AFTER
    await end()

    expect(text('cleanup')).toBe('/home/u/web/dist=102400')
    expect(text('caches')).toBe('/home/u/.cache/pip=16384')
    expect(text('explorer')).toBe('web=409600')
    expect(text('entry')).toBe('409600')
    expect(text('overview')).toBe('667648/102400/16384')
    expect(text('counts')).toBe('1/1')
  })
})
