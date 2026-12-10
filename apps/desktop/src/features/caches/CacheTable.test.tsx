// @vitest-environment happy-dom
import type { Candidate, ItemList } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'

import { BOX_LIST, BOXES, cache, checkbox, click, openRemoveOne } from './cache-harness'
import { CacheTable } from './CacheTable'

const api = vi.hoisted(() => ({
  listJobs: vi.fn(() => Promise.resolve([])),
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
