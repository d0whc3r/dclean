// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest'

import { ROOT, act$, bodies, must, renderExplorer } from './explorer-harness'

// happy-dom lays out nothing, so the list shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    scrollToIndex: () => {},
  }),
}))

afterEach(() => {
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

describe('the scan of a folder above the root', () => {
  it('widens the scan to the parent', async () => {
    const { host, calls } = await renderExplorer()
    const nav = must(host.querySelector('nav[aria-label="Path"]'), 'path')
    const parent = must(
      [...nav.querySelectorAll('button')].find((button) => button.textContent === 'u'),
      'crumb of /home/u',
    )

    await act$(() => parent.click())

    await vi.waitFor(() => expect(bodies(calls, 'start_scan')).toEqual([{ root: '/home/u' }]))
    expect([...nav.querySelectorAll('button')].map((button) => button.textContent)).toEqual([
      '/',
      'home',
      'u',
    ])
  })

  it('shows the age of the grafted folder', async () => {
    const scannedAt = new Date(Date.now() - 3 * 60_000).toISOString()
    const { host } = await renderExplorer(null, [], {
      grafted: { path: `${ROOT}/web`, scanned_at: scannedAt },
    })

    expect(host.textContent).toContain(
      `${ROOT}/web comes from the scan of 3 minutes ago: this scan did not read it again.`,
    )
  })
})
