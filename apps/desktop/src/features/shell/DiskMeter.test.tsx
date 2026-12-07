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
import { afterEach, describe, expect, it, vi } from 'vitest'

import { diskQuery } from '@/features/overview/queries'

import {
  DISK_CRITICAL_PCT,
  DISK_WARNING_PCT,
  diskTone,
  usedPercent,
  volumeLabel,
} from './disk-meter'
import { DiskMeter } from './DiskMeter'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const diskUsage = vi.hoisted(() =>
  vi.fn<(path?: string | null) => Promise<DiskUsage>>(() =>
    Promise.resolve({
      total_bytes: 500 * 1024 ** 3,
      used_bytes: 430 * 1024 ** 3,
      free_bytes: 70 * 1024 ** 3,
      mount: '/Volumes/Data',
    }),
  ),
)

vi.mock('@dclean/api', () => ({ api: { diskUsage } }))

function sampleState(): AppState {
  return {
    root: '/Users/dev',
    scanning: false,
    summary: {
      total_bytes: 20 * 1024 ** 3,
      entries: 1000,
      unreadable: 0,
      cleanable_bytes: 4 * 1024 ** 3,
      candidates: 2,
      duration_ms: 500,
    },
    error: null,
  }
}

describe('DiskMeter helpers', () => {
  it('computes used percentage, calm semantic tones, and volume labels', () => {
    expect(usedPercent({ total_bytes: 0, used_bytes: 0, free_bytes: 0, mount: '/' })).toBe(0)
    expect(usedPercent({ total_bytes: 100, used_bytes: 85, free_bytes: 15, mount: '/' })).toBe(85)

    expect(diskTone(DISK_WARNING_PCT - 1)).toBe('normal')
    expect(diskTone(DISK_WARNING_PCT)).toBe('warning')
    expect(diskTone(DISK_CRITICAL_PCT - 1)).toBe('warning')
    expect(diskTone(DISK_CRITICAL_PCT)).toBe('critical')

    expect(volumeLabel('/')).toBe('/')
    expect(volumeLabel('/Volumes/Data')).toBe('Data')
  })
})

describe('DiskMeter component', () => {
  afterEach(() => {
    diskUsage.mockClear()
  })

  it('renders the compact meter with warning tone and shows breakdown + links in popover', async () => {
    const client = new QueryClient({
      defaultOptions: { queries: { retry: false, staleTime: Number.POSITIVE_INFINITY } },
    })
    const cacheItem: Candidate = {
      path: '/Users/dev/.cargo/registry',
      size: 2 * 1024 ** 3,
      rule_id: 'cargo-cache',
      rule_name: 'Cargo cache',
      ecosystem: 'Rust',
      safety: 'safe',
      marker: null,
      clean_cmd: null,
      restore: 'cargo fetch',
      project: null,
    }
    client.setQueryData(['caches'], [cacheItem])
    client.setQueryData(
      ['candidates'],
      [{ ...cacheItem, path: '/Users/dev/app/target', size: 4 * 1024 ** 3 }],
    )

    const rootRoute = createRootRoute({
      component: () => (
        <QueryClientProvider client={client}>
          <DiskMeter state={sampleState()} />
          <Outlet />
        </QueryClientProvider>
      ),
    })
    const indexRoute = createRoute({
      getParentRoute: () => rootRoute,
      path: '/',
      component: () => null,
    })
    const cleanupRoute = createRoute({
      getParentRoute: () => rootRoute,
      path: '/cleanup',
      component: () => null,
    })
    const router = createRouter({
      routeTree: rootRoute.addChildren([indexRoute, cleanupRoute]),
      history: createMemoryHistory({ initialEntries: ['/cleanup'] }),
    })

    const container = document.createElement('div')
    document.body.append(container)
    const root = createRoot(container)

    await client.query(diskQuery('/Users/dev'))

    await act(async () => {
      root.render(<RouterProvider router={router} />)
      await router.load()
    })

    expect(diskUsage).toHaveBeenCalledTimes(1)
    expect(diskUsage).toHaveBeenCalledWith('/Users/dev')

    const trigger = container.querySelector<HTMLButtonElement>('button[data-tone]')
    expect(trigger).not.toBeNull()
    expect(trigger?.dataset.tone).toBe('warning')
    expect(trigger?.textContent).toContain('Data')
    expect(trigger?.textContent).toContain('70.0 GiB free')
    expect(trigger?.textContent).toContain('86%')

    act(() => {
      trigger?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    })

    const bodyText = document.body.textContent ?? ''
    expect(bodyText).toContain('/Volumes/Data')
    expect(bodyText).toContain('500.0 GiB')
    expect(bodyText).toContain('430.0 GiB')
    expect(bodyText).toContain('4.0 GiB')
    expect(bodyText).toContain('2.0 GiB')
    const links = [...document.body.querySelectorAll('a')].map((a) => a.textContent)
    expect(links).toContain('Overview')
    expect(links).toContain('Cleanup')

    act(() => root.unmount())
    container.remove()
    client.clear()
  })
})
