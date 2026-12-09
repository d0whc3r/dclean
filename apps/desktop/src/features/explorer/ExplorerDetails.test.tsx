// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { formatBytes } from '@/lib/format'

import {
  CHILDREN,
  ROOT,
  grid,
  names,
  openMenu,
  pressKey,
  renderExplorer,
  rightClick,
  row,
} from './explorer-harness'

// happy-dom lays out nothing, so the list shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    scrollToIndex: () => {},
  }),
}))

// A list wide enough for every column.
beforeEach(() => {
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(1000)
})

afterEach(() => {
  document.body.replaceChildren()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

function cells(r: HTMLElement): string[] {
  return [...r.querySelectorAll('[role="gridcell"]')].map((cell) => cell.textContent.trim())
}

function details(host: HTMLElement): HTMLElement {
  const panel = host.querySelector<HTMLElement>('[role="region"][aria-label="Selected entry"]')
  if (panel === null) {
    throw new Error('no details panel')
  }
  return panel
}

describe('the findings of an Explorer row', () => {
  it('shows the cleanable space, the number of candidates, their rules, and the safety', async () => {
    const { host } = await renderExplorer()

    const web = cells(row(host, 'web'))
    expect(web[4]).toBe(formatBytes(2 * 1024 ** 2))
    expect(web[5]).toBe('Safe,2Node.js')
    const api = cells(row(host, 'api'))
    expect(api[4]).toBe(formatBytes(1024 ** 2))
    expect(api[5]).toBe('Caution,1Rust (Cargo)')
    expect(cells(row(host, 'notes.txt'))[4]).toBe('none')
  })
})

describe('the details panel of the Explorer', () => {
  it('shows the size, the path, and the findings of the current entry', async () => {
    const { host } = await renderExplorer()
    const panel = details(host)

    expect(panel.textContent).toContain(formatBytes(CHILDREN[0]?.size ?? 0))
    expect(panel.textContent).toContain(`${ROOT}/web`)
    expect(panel.textContent).toContain(`${formatBytes(2 * 1024 ** 2)} cleanable in 2 findings`)
    const findings = [...panel.querySelectorAll('[aria-label="Findings"] li')].map(
      (li) => li.textContent,
    )
    expect(findings).toEqual([
      `node_modules${formatBytes(1024 ** 2)}Node.jsSafe`,
      `packages/ui/node_modules${formatBytes(1024 ** 2)}Node.jsSafe`,
    ])
  })

  it('follows the current row and offers the same actions as its menu', async () => {
    const { host } = await renderExplorer()
    await pressKey(grid(host), 'ArrowDown')

    const panel = details(host)
    expect(panel.textContent).toContain('Rust (Cargo)')
    expect(panel.textContent).toContain('Caution')
    const actions = [...panel.querySelectorAll('button')].map((b) => b.textContent.trim())
    await rightClick(row(host, 'api'))
    expect(actions).toEqual(names(await openMenu()))
  })

  it('says when an entry has no findings', async () => {
    const { host } = await renderExplorer()
    const list = grid(host)

    await pressKey(list, 'ArrowDown')
    await pressKey(list, 'ArrowDown')
    await pressKey(list, 'ArrowDown')

    expect(details(host).textContent).toContain('No findings in this folder.')
  })
})
