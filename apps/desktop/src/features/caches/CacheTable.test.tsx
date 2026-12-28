// @vitest-environment happy-dom
import type { Candidate, ItemList } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'

import { expectGone, expectLive, placeOf, rowWith } from '@/components/data-table/gone-row'

import { BOX_LIST, BOXES, cache, checkbox, click, openRemoveOne } from './cache-harness'
import { CacheTable } from './CacheTable'

const api = vi.hoisted(() => ({
  listJobs: vi.fn(() => Promise.resolve([])),
  listExclusions: vi.fn(() => Promise.resolve({ epoch: 0, entries: [] })),
  listItems: vi.fn((_path: string): Promise<ItemList[]> => Promise.resolve([])),
}))
vi.mock('@dclean/api', () => ({ api }))

// happy-dom lays out nothing, so the table shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    measureElement: () => {},
  }),
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const PIP = cache()
const actions = { busy: false, onTrash: () => {}, onRun: () => {}, onExplore: () => {} }
const queryClient = new QueryClient()
let root: Root | null = null

function show(caches: Candidate[]) {
  act(() => {
    root?.render(
      <QueryClientProvider client={queryClient}>
        <CacheTable
          caches={caches}
          current={null}
          refreshing={false}
          keepKey="0"
          onRefresh={() => {}}
          {...actions}
        />
      </QueryClientProvider>,
    )
  })
}

afterEach(() => {
  act(() => root?.unmount())
  root = null
  document.body.replaceChildren()
  queryClient.clear()
  vi.clearAllMocks()
})

it('keeps the Remove items dialog open when its row leaves the table', async () => {
  api.listItems.mockResolvedValue([BOX_LIST])
  const host = document.createElement('div')
  document.body.append(host)
  root = createRoot(host)
  show([PIP, BOXES])
  await openRemoveOne()
  await click(checkbox('box libvirt 4.3.12 generic/debian12'))

  // A finished job measures the caches again: the sizes sort the rows anew, and a row out of
  // view leaves the DOM.
  show([PIP])

  expect(document.body.textContent).toContain('Remove items of Vagrant boxes')
  expect(checkbox('box libvirt 4.3.12 generic/debian12')?.getAttribute('aria-checked')).toBe('true')
})

it('keeps each row in its place when a cleanup empties one cache and shrinks another', () => {
  const host = document.createElement('div')
  document.body.append(host)
  root = createRoot(host)
  const [big, half, small] = [3000, 2000, 1000].map((size) =>
    cache({ path: `/c/size-${size}`, rule_name: `Cache ${size}`, size }),
  )
  if (big === undefined || half === undefined || small === undefined) {
    throw new Error('three caches')
  }
  show([big, half, small])
  const places = ['size-3000', 'size-2000', 'size-1000'].map((path) => placeOf(path))
  show([small, { ...half, size: 1 }])

  expect(['size-3000', 'size-2000', 'size-1000'].map((path) => placeOf(path))).toEqual(places)
  expectGone(rowWith('size-3000'), 'No longer in this list')
  expectLive(rowWith('size-2000'))
})
