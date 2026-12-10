// @vitest-environment happy-dom
import type { Candidate } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'

import { button, cache, click } from './cache-harness'
import { Caches } from './Caches'

const api = vi.hoisted(() => ({
  listJobs: vi.fn(() => Promise.resolve([])),
  listCaches: vi.fn((): Promise<Candidate[]> => Promise.resolve([])),
  refreshCaches: vi.fn((): Promise<Candidate[]> => Promise.resolve([])),
}))
vi.mock('@dclean/api', () => ({ api }))
vi.mock('@tanstack/react-router', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  useSearch: () => ({}),
  useNavigate: () => vi.fn(),
}))
// happy-dom lays out nothing, so the table shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    measureElement: () => {},
  }),
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let root: Root | null = null

afterEach(() => {
  act(() => root?.unmount())
  root = null
  document.body.replaceChildren()
  vi.clearAllMocks()
})

it('Refresh shows the caches measured again', async () => {
  api.listCaches.mockResolvedValue([cache({ size: 4 * 1024 ** 2 })])
  api.refreshCaches.mockResolvedValue([cache({ size: 1024 ** 2 })])
  const host = document.createElement('div')
  document.body.append(host)
  root = createRoot(host)
  act(() => {
    root?.render(
      <QueryClientProvider client={new QueryClient()}>
        <Caches />
      </QueryClientProvider>,
    )
  })
  await act(() => vi.waitFor(() => expect(host.textContent).toContain('4.0 MiB')))

  await click(button('Refresh'))

  await act(() => vi.waitFor(() => expect(host.textContent).toContain('1.0 MiB')))
  expect(api.refreshCaches).toHaveBeenCalledTimes(1)
  expect(host.textContent).not.toContain('4.0 MiB')
})
