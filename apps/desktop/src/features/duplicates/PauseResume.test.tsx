// @vitest-environment happy-dom
import type {
  DuplicateSearch,
  Duplicates as Found,
  DuplicatesProgress,
  PausedDuplicates,
} from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { Duplicates } from './Duplicates'

type Search = (
  roots: string[],
  references: string[],
  minSize: number | null,
) => Promise<DuplicateSearch>

const api = vi.hoisted(() => ({
  getState: vi.fn(() => Promise.resolve({ root: '/w', scanning: false })),
  pausedDuplicates: vi.fn<() => Promise<PausedDuplicates | null>>(),
  findDuplicates: vi.fn<Search>(),
  resumeDuplicates: vi.fn<Search>(),
  pauseDuplicates: vi.fn(() => Promise.resolve(null)),
  cancelDuplicates: vi.fn(() => Promise.resolve(null)),
  onDuplicatesProgress: vi.fn<(callback: (p: DuplicatesProgress) => void) => () => void>(),
}))
vi.mock('@dclean/api', async (original) => ({ ...(await original()), api }))

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const HASHING: DuplicatesProgress = {
  phase: 'hashing',
  files: 3,
  bytes: 1024,
  total: 12,
  groups: 1,
}

const PAUSED: PausedDuplicates = {
  roots: ['/w/photos'],
  references: [],
  min_size: 2 * 1024 * 1024,
  paused_at: 0,
  progress: HASHING,
}

const FOUND: Found = {
  roots: ['/w/photos'],
  references: [],
  groups: [
    {
      len: 10,
      hash: 'a',
      files: [
        { path: '/w/photos/a.jpg', len: 10, dev: 1, ino: 1, modified_secs: 0, reference: false },
        { path: '/w/photos/b.jpg', len: 10, dev: 1, ino: 2, modified_secs: 0, reference: false },
      ],
    },
  ],
  hard_links: [],
  unreadable: [],
  errors: 0,
  changed: 0,
}

/** Lets the queries and the mutations settle. */
async function settle() {
  await act(
    () =>
      new Promise((resolve) => {
        setTimeout(resolve, 0)
      }),
  )
}

let ending: { resolve: (search: DuplicateSearch) => void; reject: (error: unknown) => void }

/** A search that ends when the test calls `end` or `fail`. */
function running(): Promise<DuplicateSearch> {
  return new Promise((resolve, reject) => {
    ending = { resolve, reject }
  })
}

/** Waits until the search no longer shows as running. */
async function ended() {
  await vi.waitFor(async () => {
    await settle()
    expect(container.textContent).not.toContain('Search running')
  })
}

async function end(search: DuplicateSearch) {
  ending.resolve(search)
  await ended()
}

async function fail(error: unknown) {
  ending.reject(error)
  await ended()
}

let listener: (progress: DuplicatesProgress) => void

function send(progress: DuplicatesProgress) {
  act(() => listener(progress))
}

let container: HTMLDivElement
let root: Root

async function render() {
  act(() =>
    root.render(
      <QueryClientProvider client={new QueryClient()}>
        <Duplicates />
      </QueryClientProvider>,
    ),
  )
  // The form waits for the paused search query.
  await vi.waitFor(async () => {
    await settle()
    expect(container.querySelector('form')).not.toBeNull()
  })
}

function button(name: string) {
  return [...container.querySelectorAll('button')].find((b) => b.textContent === name)
}

async function click(name: string) {
  const found = button(name)
  if (found === undefined) {
    throw new Error(`no button ${name}: ${container.textContent}`)
  }
  act(() => found.click())
  await settle()
}

const text = () => container.textContent ?? ''

beforeEach(() => {
  api.onDuplicatesProgress.mockImplementation((callback) => {
    listener = callback
    return () => {}
  })
  container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
  vi.clearAllMocks()
})

describe('pause and resume a search for duplicates', () => {
  it('shows Pause on a running search, and the progress so far once it paused', async () => {
    api.pausedDuplicates.mockResolvedValue(null)
    api.findDuplicates.mockReturnValue(running())
    await render()

    await click('Find duplicates')
    expect(text()).toContain('Search running')
    expect(button('Resume')).toBeUndefined()
    send(HASHING)
    await click('Pause')
    expect(api.pauseDuplicates).toHaveBeenCalledOnce()
    expect(button('Pause')?.disabled).toBe(true)

    await end({ state: 'paused', paused: PAUSED })
    expect(text()).toContain('Search paused')
    expect(text()).not.toContain('Search running')
    expect(container.querySelector('[role="status"]')?.textContent).toBe(
      'Hashing the files that share a size: 3 of 12 reads (25%), 1.0 KiB read, 1 groups so far.',
    )
    expect(button('Pause')).toBeUndefined()
    expect(button('Resume')).toBeDefined()
    expect(button('New search')).toBeDefined()
  })

  it('resumes the search that paused before a restart, with its folders, until it finishes', async () => {
    api.pausedDuplicates.mockResolvedValue(PAUSED)
    api.resumeDuplicates.mockReturnValue(running())
    await render()
    expect(text()).toContain('Search paused')

    await click('Resume')
    expect(api.resumeDuplicates).toHaveBeenCalledWith(['/w/photos'], [], 2 * 1024 * 1024)
    expect(text()).toContain('Search running')

    await end({ state: 'finished', found: FOUND })
    expect(text()).toContain('10 B in 1 groups of duplicate files')
    expect(text()).not.toContain('Search paused')
    expect(text()).not.toContain('Search running')
    expect(button('Find duplicates')).toBeDefined()
  })

  it('cancels a running search and a paused one', async () => {
    api.pausedDuplicates.mockResolvedValue(PAUSED)
    api.findDuplicates.mockReturnValue(running())
    await render()

    await click('Cancel')
    expect(api.cancelDuplicates).toHaveBeenCalledOnce()
    expect(text()).toContain('The search was cancelled.')
    expect(text()).not.toContain('Search paused')

    await click('Find duplicates')
    expect(text()).not.toContain('The search was cancelled.')
    await click('Cancel')
    await end({ state: 'cancelled' })
    expect(api.cancelDuplicates).toHaveBeenCalledTimes(2)
    expect(text()).toContain('The search was cancelled.')
    expect(text()).not.toContain('Search running')
  })

  it('offers a new search when the resume is refused', async () => {
    api.pausedDuplicates.mockResolvedValue(PAUSED)
    api.resumeDuplicates.mockReturnValue(running())
    api.findDuplicates.mockReturnValue(new Promise(() => {}))
    await render()

    await click('Resume')
    await fail(
      new Error('the folders or the smallest size changed since the pause: start a new search'),
    )
    expect(text()).toContain('the folders or the smallest size changed since the pause')

    await click('New search')
    expect(api.findDuplicates).toHaveBeenCalledWith(['/w/photos'], [], 2 * 1024 * 1024)
  })
})
