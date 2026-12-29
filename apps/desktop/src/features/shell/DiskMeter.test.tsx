// @vitest-environment happy-dom
import type { AppState, Candidate, DiskUsage } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
  RouterProvider,
} from '@tanstack/react-router'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { Overview } from '@/features/overview/Overview'
import { DISK_POLL_MS, useOverview } from '@/features/overview/queries'

import {
  DISK_CRITICAL_PCT,
  DISK_WARNING_PCT,
  diskTone,
  snapshotNote,
  usedPercent,
  volumeLabel,
} from './disk-meter'
import { DiskMeter } from './DiskMeter'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const GIB = 1024 ** 3

function disk(freeGib: number, localSnapshots: number | null = 0): DiskUsage {
  return {
    total_bytes: 500 * GIB,
    used_bytes: (500 - freeGib) * GIB,
    free_bytes: freeGib * GIB,
    mount: '/Volumes/Data',
    local_snapshots: localSnapshots,
  }
}

const CACHE: Candidate = {
  path: '/Users/dev/.cargo/registry',
  size: 2 * GIB,
  logical_bytes: 0,
  reclaimable_bytes: 0,
  estimated: false,
  size_notes: [],
  rule_id: 'cargo-cache',
  rule_name: 'Cargo cache',
  ecosystem: 'Rust',
  safety: 'safe',
  marker: null,
  clean_cmd: null,
  docs_url: null,
  items: [],
  restore: 'cargo fetch',
  report_only: false,
  project: null,
  group: { key: '/', name: '', source: 'folder', checkout: null, reason: null },
  guard: null,
}

const api = vi.hoisted(() => ({
  diskUsage: vi.fn<(path?: string | null) => Promise<DiskUsage>>(),
  getState: vi.fn(),
  listCandidates: vi.fn(),
  listCaches: vi.fn(),
  listJobs: vi.fn(() => Promise.resolve([])),
  trashStatus: vi.fn(() =>
    Promise.resolve({ bytes: 1024 ** 3, items: 3, accessible: true, dirs: ['/Users/dev/.Trash'] }),
  ),
}))

vi.mock('@dclean/api', () => ({ api }))

function sampleState(): AppState {
  return {
    version: '0.6.1',
    root: '/Users/dev',
    scanning: false,
    summary: {
      total_bytes: 20 * 1024 ** 3,
      entries: 1000,
      unreadable: 0,
      unreadable_paths: [],
      cleanable_bytes: 4 * 1024 ** 3,
      candidates: 2,
      duration_ms: 500,
    },
    error: null,
    outcome: 'finished',
    imported: null,
  }
}

describe('DiskMeter helpers', () => {
  it('computes used percentage, calm semantic tones, and volume labels', () => {
    expect(usedPercent({ ...disk(0), total_bytes: 0, used_bytes: 0 })).toBe(0)
    expect(usedPercent({ ...disk(0), total_bytes: 100, used_bytes: 85, free_bytes: 15 })).toBe(85)

    expect(diskTone(DISK_WARNING_PCT - 1)).toBe('normal')
    expect(diskTone(DISK_WARNING_PCT)).toBe('warning')
    expect(diskTone(DISK_CRITICAL_PCT - 1)).toBe('warning')
    expect(diskTone(DISK_CRITICAL_PCT)).toBe('critical')

    expect(volumeLabel('/')).toBe('/')
    expect(volumeLabel('/Volumes/Data')).toBe('Data')
  })

  it('writes the snapshot note for snapshots present, unavailable, and none', () => {
    expect(snapshotNote(disk(70, 3))).toBe(
      'Free space may not grow after a cleanup because 3 local snapshots keep the blocks.',
    )
    expect(snapshotNote(disk(70, 1))).toBe(
      'Free space may not grow after a cleanup because 1 local snapshot keeps the blocks.',
    )
    expect(snapshotNote(disk(70, null))).toBe(
      'Snapshot analysis is unavailable on this filesystem.',
    )
    expect(snapshotNote(disk(70, 0))).toBeNull()
  })
})

/** Loads the lists the way the Overview page does, so the meter popover can read them. */
function OverviewLists() {
  useOverview()
  return null
}

/** Waits one real timeout: TanStack Query hands its updates to React in a `setTimeout`. */
async function settle() {
  await act(async () => {
    await new Promise((resolve) => {
      setTimeout(resolve, 0)
    })
  })
}

async function renderMeter(client: QueryClient, withLists = false, initialPath = '/cleanup') {
  const rootRoute = createRootRoute({
    component: () => (
      <QueryClientProvider client={client}>
        <DiskMeter state={sampleState()} />
        {withLists && <OverviewLists />}
        <Outlet />
      </QueryClientProvider>
    ),
  })
  const childRoute = (path: string) =>
    createRoute({ getParentRoute: () => rootRoute, path, component: () => null })
  const router = createRouter({
    routeTree: rootRoute.addChildren([
      createRoute({ getParentRoute: () => rootRoute, path: '/', component: Overview }),
      childRoute('/cleanup'),
    ]),
    history: createMemoryHistory({ initialEntries: [initialPath] }),
  })
  const container = document.createElement('div')
  document.body.append(container)
  const root = createRoot(container)
  await act(async () => {
    root.render(<RouterProvider router={router} />)
    await router.load()
  })
  await settle()
  return {
    container,
    trigger: () => container.querySelector<HTMLButtonElement>('button[data-tone]'),
    unmount: () => {
      act(() => root.unmount())
      container.remove()
    },
  }
}

describe('DiskMeter component', () => {
  beforeEach(() => {
    // Only the poll interval is faked; the router and React keep real timeouts.
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] })
  })

  afterEach(() => {
    vi.useRealTimers()
    vi.clearAllMocks()
    document.body.replaceChildren()
  })

  it('renders the compact meter with warning tone and shows breakdown + links in popover', async () => {
    api.diskUsage.mockResolvedValue(disk(70))
    api.getState.mockResolvedValue(sampleState())
    api.listCaches.mockResolvedValue([CACHE])
    api.listCandidates.mockResolvedValue([
      { ...CACHE, path: '/Users/dev/app/target', size: 3 * GIB },
    ])
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
    const meter = await renderMeter(client, true)

    const trigger = meter.trigger()
    expect(trigger?.dataset.tone).toBe('warning')
    expect(trigger?.getAttribute('aria-label')).toBe('Disk /Volumes/Data: 70.0 GiB free, 86% used')
    expect(trigger?.textContent).toBe('Data70.0 GiB free86%')

    act(() => {
      trigger?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    })

    const rows = Object.fromEntries(
      [...document.body.querySelectorAll('dt')].map((dt) => [
        dt.textContent,
        dt.nextElementSibling?.textContent,
      ]),
    )
    expect(rows).toEqual({
      Total: '500.0 GiB',
      Used: '430.0 GiB (86%)',
      Free: '70.0 GiB',
      'Reclaimable artifacts': '3.0 GiB',
      'Tool caches': '2.0 GiB',
      Trash: '1.0 GiB, 3 items',
    })
    const links = [...document.body.querySelectorAll('a')].map((a) => a.textContent)
    expect(links).toEqual(['Overview', 'Cleanup'])

    meter.unmount()
  })

  it('shows new numbers after each poll and after a disk invalidation', async () => {
    api.diskUsage
      .mockResolvedValueOnce(disk(60))
      .mockResolvedValueOnce(disk(50))
      .mockResolvedValue(disk(40))
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
    const meter = await renderMeter(client)
    expect(meter.trigger()?.textContent).toContain('60.0 GiB free')

    await act(async () => {
      await vi.advanceTimersByTimeAsync(DISK_POLL_MS)
    })
    await settle()
    expect(meter.trigger()?.textContent).toContain('50.0 GiB free')

    await act(async () => {
      await client.invalidateQueries({ queryKey: ['disk'] })
    })
    await settle()
    expect(meter.trigger()?.textContent).toContain('40.0 GiB free')

    meter.unmount()
  })
  it.each([
    [3, 'Free space may not grow after a cleanup because 3 local snapshots keep the blocks.'],
    [null, 'Snapshot analysis is unavailable on this filesystem.'],
    [0, null],
  ])(
    'shows the snapshot note for %s snapshots in the popover and on the Overview Disk panel',
    async (count, note) => {
      api.diskUsage.mockResolvedValue(disk(70, count))
      api.getState.mockResolvedValue(sampleState())
      api.listCaches.mockResolvedValue([CACHE])
      api.listCandidates.mockResolvedValue([])
      const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
      const page = await renderMeter(client, true, '/')
      await settle()

      const panel = page.container
        .querySelector('[role="group"][aria-label="Disk"]')
        ?.closest('[data-slot="card"]')
      expect(panel).not.toBeNull()
      expect(panel?.querySelector('[role="note"]')?.textContent ?? null).toBe(note)

      act(() => {
        page.trigger()?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
      })
      const popover = document.body.querySelector('[role="note"][aria-label="Snapshots"]')
      expect(popover?.textContent ?? null).toBe(note)

      page.unmount()
    },
  )
})
