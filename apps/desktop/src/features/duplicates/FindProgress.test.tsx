// @vitest-environment happy-dom
import { api, type DuplicatesProgress } from '@dclean/api'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { FindProgress } from './FindProgress'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

describe('FindProgress', () => {
  afterEach(() => {
    vi.restoreAllMocks()
    vi.useRealTimers()
  })

  it('shows the phase, the counts, and the elapsed time of the running search', () => {
    vi.useFakeTimers()
    const listeners: ((progress: DuplicatesProgress) => void)[] = []
    const send = (progress: DuplicatesProgress) => listeners.forEach((l) => l(progress))
    const stop = vi.fn<() => void>()
    vi.spyOn(api, 'onDuplicatesProgress').mockImplementation((callback) => {
      listeners.push(callback)
      return stop
    })
    const container = document.createElement('div')
    const root = createRoot(container)
    act(() => root.render(<FindProgress onPause={() => {}} onCancel={() => {}} stopping={false} />))
    const status = () => container.querySelector('[role="status"]')?.textContent

    expect(status()).toBe('Starting the search, 0 s.')
    act(() => send({ phase: 'listing', files: 12, bytes: 2048, total: 0, groups: 0 }))
    expect(status()).toBe('Listing the files: 12 files, 2.0 KiB, 0 s.')

    act(() => {
      vi.advanceTimersByTime(3000)
      send({ phase: 'hashing', files: 3, bytes: 1024, total: 12, groups: 1 })
    })
    expect(status()).toBe(
      'Hashing the files that share a size: 3 of 12 reads (25%), 1.0 KiB read, 1 groups so far, 3 s.',
    )
    expect(container.querySelector('progress')?.getAttribute('value')).toBe('3')

    act(() => root.unmount())
    expect(stop).toHaveBeenCalledOnce()
  })
})
