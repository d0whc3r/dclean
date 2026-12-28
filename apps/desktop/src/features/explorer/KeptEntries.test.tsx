// @vitest-environment happy-dom
import type { Job, TreeEntry } from '@dclean/api'
import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'

import { expectGone, expectLive } from '@/components/data-table/gone-row'

import { CHILDREN, renderExplorer, ROOT, row } from './explorer-harness'

// happy-dom lays out nothing, so the table shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    measureElement: () => {},
    scrollToIndex: () => {},
  }),
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const DONE: Job = {
  id: 1,
  path: `${ROOT}/web`,
  action: 'trash',
  state: 'done',
  freed_bytes: 0,
  error: null,
  output: [],
}

afterEach(() => {
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

it('keeps a cleaned folder in its row, disabled, and moves no other row', async () => {
  let children: TreeEntry[] = CHILDREN
  const { host, client } = await renderExplorer(null, [], {
    answers: { list_children: () => children, list_jobs: () => [DONE] },
  })
  const place = row(host, 'api').getAttribute('aria-rowindex')
  children = CHILDREN.filter((entry) => entry.name !== 'web')
  await act(() => client.invalidateQueries())
  await act(() => vi.waitFor(() => expectGone(row(host, 'web'), 'In the Trash')))

  expect(row(host, 'api').getAttribute('aria-rowindex')).toBe(place)
  expectLive(row(host, 'api'))
})
