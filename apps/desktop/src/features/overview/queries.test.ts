// @vitest-environment happy-dom
// TanStack Query skips the poll when it finds no window, so the test needs a DOM.
import { QueryClient, QueryObserver } from '@tanstack/react-query'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { DISK_POLL_MS, diskQuery } from './queries'

const diskUsage = vi.hoisted(() =>
  vi.fn(() => Promise.resolve({ total_bytes: 100, used_bytes: 40, free_bytes: 60, mount: '/' })),
)

vi.mock('@dclean/api', () => ({ api: { diskUsage } }))

describe('diskQuery', () => {
  afterEach(() => {
    vi.useRealTimers()
    diskUsage.mockClear()
  })

  it('reads the disk again every 5 s while observed, and after an invalidation', async () => {
    vi.useFakeTimers()
    const client = new QueryClient()
    const stop = new QueryObserver(client, diskQuery).subscribe(() => {})

    await vi.advanceTimersByTimeAsync(0)
    expect(diskUsage).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(DISK_POLL_MS)
    expect(diskUsage).toHaveBeenCalledTimes(2)
    // A clean ends with `invalidateQueries()`, so the meter reads the disk at once.
    await client.invalidateQueries()
    expect(diskUsage).toHaveBeenCalledTimes(3)

    stop()
    await vi.advanceTimersByTimeAsync(DISK_POLL_MS * 3)
    expect(diskUsage).toHaveBeenCalledTimes(3)
  })
})
