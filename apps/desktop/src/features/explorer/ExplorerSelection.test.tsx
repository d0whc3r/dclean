// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest'

import { GUARDED_TITLE } from '@/features/cleanup/grouping'

import {
  ROOT,
  act$,
  bodies,
  button,
  grid,
  items,
  must,
  openMenu,
  ops,
  pressKey,
  renderExplorer,
  rightClick,
  row,
  type Call,
} from './explorer-harness'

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

function checkbox(host: HTMLElement, name: string): HTMLElement | null {
  return row(host, name).querySelector<HTMLElement>(
    `[role="checkbox"][aria-label="Select ${name}"]`,
  )
}

async function check(host: HTMLElement, name: string) {
  await act$(() => checkbox(host, name)?.click())
}

/** The selection bar, found by its status line. */
function bar(): HTMLElement | null {
  const status = [...document.querySelectorAll('[role="status"]')].find((s) =>
    s.textContent.includes('selected'),
  )
  return status?.closest<HTMLElement>('.sticky') ?? null
}

function shownBar(): HTMLElement {
  return must(bar(), 'selection bar')
}

/** The body of the first call of `op`, once the view made it. */
function body(calls: Call[], op: string) {
  return vi.waitFor(() => must(bodies(calls, op)[0], `call of ${op}`))
}

const TRASHED = [
  { path: `${ROOT}/web/node_modules`, action: 'trash' },
  { path: `${ROOT}/web/packages/ui/node_modules`, action: 'trash' },
  { path: `${ROOT}/api/target`, action: 'trash' },
]

describe('the selection of Explorer rows', () => {
  it('shows a selection bar that moves the findings of the rows to the Trash', async () => {
    const { host, calls } = await renderExplorer()

    await check(host, 'web')
    await check(host, 'api')

    expect(bar()?.textContent).toContain('3 selected')
    await act$(() => button(shownBar(), 'Move to Trash').click())
    expect(await body(calls, 'start_jobs')).toEqual({ items: TRASHED })
    await vi.waitFor(() => expect(bar()).toBeNull())
  })

  it('keeps a row selected when its findings could not all be queued', async () => {
    const { host } = await renderExplorer(null, [`${ROOT}/api/target`])
    await check(host, 'web')
    await check(host, 'api')

    await act$(() => button(shownBar(), 'Move to Trash').click())

    await vi.waitFor(() => expect(bar()?.textContent).toContain('1 selected'))
    expect(checkbox(host, 'api')?.getAttribute('aria-checked')).toBe('true')
    expect(checkbox(host, 'web')?.getAttribute('aria-checked')).toBe('false')
  })

  it('asks before a permanent delete, as Cleanup does', async () => {
    const { host, calls } = await renderExplorer()
    await check(host, 'api')

    await act$(() => button(shownBar(), 'Delete permanently').click())
    const dialog = await vi.waitFor(() =>
      must(document.querySelector<HTMLElement>('[role="alertdialog"]'), 'dialog'),
    )
    expect(dialog.textContent).toContain('Delete permanently?')
    expect(ops(calls)).not.toContain('start_jobs')
    await act$(() => button(dialog, 'Delete permanently').click())

    expect(await body(calls, 'start_jobs')).toEqual({
      items: [{ path: `${ROOT}/api/target`, action: 'delete' }],
    })
  })

  it('ignores the selected findings, and protects their projects', async () => {
    const { host, calls } = await renderExplorer()
    await check(host, 'web')

    await act$(() => button(shownBar(), 'Ignore').click())
    expect(await body(calls, 'exclude_paths')).toEqual({
      paths: [`${ROOT}/web/node_modules`, `${ROOT}/web/packages/ui/node_modules`],
      kind: 'ignore',
    })

    await check(host, 'web')
    await act$(() => button(shownBar(), 'Protect 2 projects').click())
    await vi.waitFor(() => expect(bodies(calls, 'exclude_paths')).toHaveLength(2))
    expect(bodies(calls, 'exclude_paths')[1]).toEqual({
      paths: [`${ROOT}/web`, `${ROOT}/web/packages/ui`],
      kind: 'protect',
    })
  })

  it('keeps guarded candidates out of the bulk selection, by mouse and by keyboard', async () => {
    const { host } = await renderExplorer()
    const guarded = checkbox(host, 'repo')
    expect(guarded?.dataset.disabled).toBeDefined()
    expect(guarded?.getAttribute('title')).toBe(GUARDED_TITLE)

    const list = grid(host)
    await pressKey(list, 'ArrowDown')
    await pressKey(list, 'ArrowDown')
    await pressKey(list, ' ')
    expect(bar()).toBeNull()

    await rightClick(row(host, 'repo'))
    const clean = items(await openMenu()).find((item) => item.name.startsWith('Move'))
    expect(clean).toEqual({ name: 'Move to Trash', off: true })
  })

  it('selects the current row with Space', async () => {
    const { host } = await renderExplorer()

    await pressKey(grid(host), ' ')

    expect(bar()?.textContent).toContain('2 selected')
  })
})

describe('the Explorer of a scan export', () => {
  it('turns every action off', async () => {
    const { host } = await renderExplorer({ root: ROOT, scanned_at: '2026-12-07T10:00:00Z' })

    const list = grid(host)
    expect(list.querySelectorAll('[role="checkbox"]')).toHaveLength(0)
    await pressKey(list, ' ')
    expect(bar()).toBeNull()

    await rightClick(row(host, 'web'))
    const menu = items(await openMenu())
    expect(menu.length).toBeGreaterThan(0)
    expect(menu.filter((item) => !item.off)).toEqual([])

    await act$(() => button(row(host, 'Fixture App.app'), 'Actions for Fixture App.app').click())
    expect(items(await openMenu()).filter((item) => !item.off)).toEqual([])

    const panel = host.querySelector('[role="region"][aria-label="Selected entry"]')
    expect(panel?.querySelectorAll('button')).toHaveLength(0)
    expect(panel?.textContent).toContain('A scan export is read-only')
  })
})
