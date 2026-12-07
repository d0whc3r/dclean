// @vitest-environment happy-dom
// TanStack Query skips the poll when it finds no window, so the test needs a DOM.
import { QueryClient, QueryObserver } from '@tanstack/react-query'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { DISK_POLL_MS, DISK_QUERY_PREFIX, diskQuery } from './queries'

const diskUsage = vi.hoisted(() =>
  vi.fn(() => Promise.resolve({ total_bytes: 100, used_bytes: 40, free_bytes: 60, mount: '/' })),
)

vi.mock('@dclean/api', () => ({ api: { diskUsage } }))

describe('diskQuery', () => {
  afterEach(() => {
    vi.useRealTimers()
    diskUsage.mockClear()
  })

  it('shares one cache entry per root, polls at 20 s, and refreshes on invalidation', async () => {
    vi.useFakeTimers()
    const client = new QueryClient()
    const query = diskQuery('/Users/dev')
    const stopA = new QueryObserver(client, query).subscribe(() => {})
    const stopB = new QueryObserver(client, query).subscribe(() => {})

    await vi.advanceTimersByTimeAsync(0)
    expect(diskUsage).toHaveBeenCalledTimes(1)
    expect(diskUsage).toHaveBeenCalledWith('/Users/dev')
    expect(query.queryKey).toEqual([...DISK_QUERY_PREFIX, '/Users/dev'])
    expect(query.refetchIntervalInBackground).toBe(false)
    expect(query.refetchOnWindowFocus).toBe('always')

    await vi.advanceTimersByTimeAsync(DISK_POLL_MS)
    expect(diskUsage).toHaveBeenCalledTimes(2)
    // A clean or scan ends with `invalidateQueries({ queryKey: ['disk'] })`, refreshing immediately.
    await client.invalidateQueries({ queryKey: DISK_QUERY_PREFIX })
    expect(diskUsage).toHaveBeenCalledTimes(3)

    stopA()
    stopB()
    await vi.advanceTimersByTimeAsync(DISK_POLL_MS * 3)
    expect(diskUsage).toHaveBeenCalledTimes(3)
  })
})
