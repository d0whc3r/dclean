// @vitest-environment happy-dom
import type { AppState, ScanProgress as Progress } from '@dclean/api'
import { QueryClient, QueryClientProvider, useQuery } from '@tanstack/react-query'
import { act, createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { ScanProgress } from '@/features/shell/ScanProgress'

import { useCancelScan, useStartScan } from './scan-actions'
import { scanProgressQuery, scanStoppingQuery, useScanEvents } from './scan-events'
import { stateQuery } from './section-queries'

type Listener = (data: unknown) => void

const bus = vi.hoisted(() => new Map<string, Set<Listener>>())
const on = vi.hoisted(() => (type: string) => (callback: Listener) => {
  const listeners = bus.get(type) ?? new Set<Listener>()
  bus.set(type, listeners.add(callback))
  return () => listeners.delete(callback)
})
const api = vi.hoisted(() => {
  return {
    cancelScan: vi.fn(() => Promise.resolve(null)),
    startScan: vi.fn(() => Promise.resolve(null)),
    // The poll never answers, so only the events change the state.
    getState: vi.fn(() => new Promise<never>(() => {})),
    onScanProgress: on('scan_progress'),
    onScanFound: on('scan_found'),
    onScanEnded: on('scan_ended'),
    onStateUpdated: on('state_updated'),
    listChildren: vi.fn(() => Promise.resolve([])),
  }
})
vi.mock('@dclean/api', () => ({ api }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

/** Lets React Query notify the views, which it does on a timer. */
function tick() {
  return new Promise<void>((resolve) => {
    setTimeout(resolve, 0)
  })
}

/** Delivers an event, then lets the views update. */
async function send(type: string, data: unknown) {
  await act(async () => {
    for (const listener of bus.get(type) ?? []) {
      listener(data)
    }
    await tick()
  })
}

function appState(patch: Partial<AppState> = {}): AppState {
  return {
    version: '0.6.1',
    root: '/home/u',
    scanning: false,
    summary: null,
    error: null,
    outcome: null,
    imported: null,
    ...patch,
  }
}

const PROGRESS: Progress = {
  phase: 'caches',
  elapsed_ms: 900,
  entries_per_sec: 1000,
  entries: 900,
  bytes: 4096,
  current: '/home/u/.cache/pip',
  unreadable: 0,
  candidates: 1,
  cleanable_bytes: 4096,
  done: 3,
  total: 8,
}

/** The top bar part of the scan: the progress with Stop, or the outcome after the end. */
function Probe() {
  const progress = useScanEvents()
  const state = useQuery(stateQuery).data
  const stopping = useQuery(scanStoppingQuery).data ?? false
  const cancel = useCancelScan()
  const start = useStartScan()
  const status =
    state?.scanning === true
      ? createElement(ScanProgress, { progress, stopping, onStop: () => cancel.mutate() })
      : createElement('span', null, `outcome: ${state?.outcome ?? 'none'}`)
  return createElement(
    'div',
    null,
    status,
    createElement('a', { id: 'rescan', onClick: () => start.mutate(null) }, ''),
  )
}

/** A folder of the Explorer, which reads the children of the root. */
function Folder() {
  useQuery({ queryKey: ['children', 0], queryFn: () => api.listChildren() })
  return null
}

async function render(state: AppState): Promise<QueryClient> {
  const client = new QueryClient()
  client.setQueryData(stateQuery.queryKey, state)
  client.setQueryData(['candidates'], [])
  const host = document.createElement('div')
  document.body.append(host)
  // The first read of the progress ends before the first event.
  await act(async () => {
    createRoot(host).render(
      createElement(QueryClientProvider, { client }, createElement(Probe), createElement(Folder)),
    )
    await tick()
  })
  return client
}

const text = () => document.body.textContent ?? ''
const stopButton = () => document.querySelector('button')

async function click(element: HTMLElement | null) {
  await act(async () => {
    element?.click()
    await tick()
  })
}

afterEach(() => {
  document.body.innerHTML = ''
  bus.clear()
  api.cancelScan.mockClear()
  api.startScan.mockClear()
  api.listChildren.mockClear()
})

/**
 * How the end of a scan reaches the UI: Tauri delivers every event; a lagging SSE client of
 * `dclean web` loses `scan_ended` and gets a `state_updated` snapshot in its place.
 */
const TRANSPORTS = {
  tauri: (state: AppState) => send('scan_ended', state),
  http: (state: AppState) => send('state_updated', state),
}

describe.each(Object.entries(TRANSPORTS))('on the %s transport', (_, end) => {
  it('leaves the scanning state at the end, clears the progress, and reads the results again', async () => {
    const client = await render(appState({ scanning: true }))
    await send('scan_progress', PROGRESS)
    expect(text()).toContain('Reading the global caches 3 of 8')

    await end(appState({ outcome: 'finished' }))

    expect(text()).toBe('outcome: finished')
    expect(client.getQueryData(scanProgressQuery.queryKey)).toBeNull()
    expect(client.getQueryState(['candidates'])?.isInvalidated).toBe(true)
  })

  it('shows the pending Stop until the scan ends cancelled', async () => {
    const client = await render(appState({ scanning: true }))
    await send('scan_progress', PROGRESS)

    await click(stopButton())
    expect(api.cancelScan).toHaveBeenCalledOnce()
    expect(stopButton()?.textContent).toBe('Stopping…')
    expect(stopButton()?.disabled).toBe(true)
    // The state stays scanning until the scan stops.
    await send('state_updated', appState({ scanning: true }))
    expect(stopButton()?.textContent).toBe('Stopping…')

    await end(appState({ outcome: 'cancelled' }))

    expect(text()).toBe('outcome: cancelled')
    expect(client.getQueryData(scanProgressQuery.queryKey)).toBeNull()
    expect(client.getQueryData(scanStoppingQuery.queryKey)).toBe(false)
  })
})

describe('a new scan after a Stop', () => {
  it('that this client starts ends the pending Stop', async () => {
    await render(appState({ scanning: true }))
    await send('scan_progress', PROGRESS)
    await click(stopButton())
    expect(stopButton()?.textContent).toBe('Stopping…')

    // The replaced scan sends no `scan_ended`.
    await click(document.querySelector<HTMLElement>('#rescan'))
    expect(api.startScan).toHaveBeenCalledOnce()
    await send('scan_progress', { ...PROGRESS, phase: 'tree', elapsed_ms: 10, done: 0, total: 0 })

    expect(stopButton()?.textContent).toBe('Stop')
    expect(stopButton()?.disabled).toBe(false)
  })

  it('that another client starts ends the pending Stop at its first tree progress', async () => {
    await render(appState({ scanning: true }))
    await send('scan_progress', { ...PROGRESS, phase: 'tree', elapsed_ms: 900, done: 0, total: 0 })
    await click(stopButton())
    // More progress of the same scan keeps the pending Stop.
    await send('scan_progress', { ...PROGRESS, phase: 'tree', elapsed_ms: 950, done: 0, total: 0 })
    expect(stopButton()?.textContent).toBe('Stopping…')

    await send('scan_progress', { ...PROGRESS, phase: 'tree', elapsed_ms: 10, done: 0, total: 0 })

    expect(stopButton()?.textContent).toBe('Stop')
    expect(stopButton()?.disabled).toBe(false)
  })
})

describe('a state_updated snapshot', () => {
  it('ends a short scan that the state never showed running', async () => {
    const client = await render(appState())
    await send('scan_progress', PROGRESS)

    await send('state_updated', appState({ outcome: 'finished' }))

    expect(text()).toBe('outcome: finished')
    expect(client.getQueryData(scanProgressQuery.queryKey)).toBeNull()
    expect(client.getQueryState(['candidates'])?.isInvalidated).toBe(true)
  })

  it('of a cleanup, with no scan, reads no result again', async () => {
    const client = await render(appState({ outcome: 'finished' }))

    await send('state_updated', appState({ outcome: 'finished' }))

    expect(client.getQueryState(['candidates'])?.isInvalidated).toBe(false)
  })
})

describe('the start of a scan', () => {
  it('refetches the folders when a scan starts', async () => {
    await render(appState({ outcome: 'finished' }))
    expect(api.listChildren).toHaveBeenCalledOnce()

    await send(
      'state_updated',
      appState({
        scanning: true,
        imported: { root: '/home/u', scanned_at: '2026-12-07T10:00:00Z', cached: true },
      }),
    )

    expect(api.listChildren).toHaveBeenCalledTimes(2)
  })
})
