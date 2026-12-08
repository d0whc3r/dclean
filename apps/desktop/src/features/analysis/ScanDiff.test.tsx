// @vitest-environment happy-dom
import type { ScanDiff } from '@dclean/api'
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from '@tanstack/react-router'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, it } from 'vitest'

import { ScanDiffView } from './Panels'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const MIB = 1024 * 1024

const delta = (current: number, previous: number) => ({
  current,
  previous,
  change: current - previous,
  percent: previous > 0 ? ((current - previous) * 100) / previous : null,
})

const DIFF: ScanDiff = {
  root: '/src',
  current_at: '2026-12-08T10:00:00Z',
  previous_at: '2026-12-01T10:00:00Z',
  reason: null,
  caution: null,
  total: delta(1000 * MIB, 900 * MIB),
  cleanable: delta(300 * MIB, 200 * MIB),
  by_ecosystem: [
    { key: 'rust', status: 'grown', delta: delta(250 * MIB, 150 * MIB) },
    { key: 'python', status: 'new', delta: delta(50 * MIB, 0) },
    { key: 'go', status: 'unchanged', delta: delta(10, 10) },
  ],
  by_project: [
    { key: '/src/app', status: 'grown', delta: delta(250 * MIB, 150 * MIB) },
    { key: '/src/old', status: 'gone', delta: delta(0, 50 * MIB) },
  ],
}

async function render(diff: ScanDiff) {
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  const router = createRouter({
    routeTree: createRootRoute({ component: () => <ScanDiffView diff={diff} /> }),
    history: createMemoryHistory({ initialEntries: ['/analysis'] }),
  })
  await act(async () => {
    root.render(<RouterProvider router={router} />)
    await router.load()
  })
  return { host, unmount: () => act(() => root.unmount()) }
}

it('shows the changes since the previous scan, linked to their candidates', async () => {
  const { host, unmount } = await render(DIFF)
  const text = host.textContent

  expect(text).toContain('Cleanable now 300.0 MiB, +100.0 MiB (+50%) since the scan of 2026-12-01')
  expect(text).toContain('+50.0 MiB, new')
  expect(text).toContain('−50.0 MiB (−100%), not found now')
  expect(text).not.toContain('same')
  expect(host.querySelector('[role="note"]')).toBeNull()
  const hrefs = [...host.querySelectorAll('a')].map((a) => a.getAttribute('href'))
  expect(hrefs).toContain('/cleanup?ecosystem=rust')
  expect(hrefs).toContain('/cleanup?project=%2Fsrc%2Fold')
  unmount()
})

it('shows the caution with the numbers, and the reason without them', async () => {
  const caution = 'The rules changed between the two scans.'
  const cautioned = await render({ ...DIFF, caution })
  expect(cautioned.host.querySelector('[role="note"]')?.textContent).toBe(caution)
  expect(cautioned.host.textContent).toContain('Cleanable now')
  cautioned.unmount()

  const reason = 'Only one scan of this folder: scan it again later to compare.'
  const alone = await render({
    ...DIFF,
    reason,
    previous_at: null,
    total: null,
    cleanable: null,
    by_ecosystem: [],
    by_project: [],
  })
  expect(alone.host.textContent).toBe(reason)
  alone.unmount()
})
