// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest'

import {
  ROOT,
  act$,
  bodies,
  button,
  grid,
  must,
  names,
  openMenu,
  ops,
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

afterEach(() => {
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

const FOLDER = [
  'Open in Explorer',
  'Reveal in file manager',
  'Copy path',
  'New rule from this folder',
  'Find duplicates here',
  'Scan only this folder',
]

function menuItem(menu: HTMLElement, name: string): HTMLElement {
  const found = [...menu.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
    (item) => item.textContent.trim() === name,
  )
  if (found === undefined) {
    throw new Error(`no item ${name}`)
  }
  return found
}

describe('the menu of an Explorer entry', () => {
  it('opens on a right click of a row with the finding and the folder actions', async () => {
    const { host } = await renderExplorer()

    await rightClick(row(host, 'web'))

    const menu = await openMenu()
    expect(menu.getAttribute('aria-label')).toBe('Actions for web')
    expect(names(menu)).toEqual([
      'Move 2 folders to Trash',
      'Protect 2 projects',
      'Ignore 2 folders',
      'Show in Cleanup',
      ...FOLDER,
      'Move the whole folder to Trash…',
    ])
    for (const name of names(menu)) {
      expect(name).not.toBe('')
    }
  })

  it('opens from the keyboard on the current row, with Shift F10 and the menu key', async () => {
    const { host } = await renderExplorer()
    const list = grid(host)

    await pressKey(list, 'ArrowDown')
    await pressKey(list, 'F10', { shiftKey: true })
    const menu = await openMenu()
    expect(menu.getAttribute('aria-label')).toBe('Actions for api')
    await pressKey(menu, 'Escape')
    await vi.waitFor(() => expect(document.querySelector('[role="menu"]')).toBeNull())

    await pressKey(list, 'ContextMenu')
    expect((await openMenu()).getAttribute('aria-label')).toBe('Actions for api')
  })

  it('opens from the button of a row, and runs the clean command of the rule', async () => {
    const { host, calls } = await renderExplorer()

    await act$(() => button(row(host, 'api'), 'Actions for api').click())
    const menu = await openMenu()
    expect(names(menu)).toContain('Run 1 clean command')
    await act$(() => menuItem(menu, 'Run 1 clean command').click())

    await vi.waitFor(() => expect(ops(calls)).toContain('start_jobs'))
    expect(bodies(calls, 'start_jobs')[0]).toEqual({
      items: [{ path: `${ROOT}/api/target`, action: 'command' }],
    })
  })

  it('opens on a right click of a treemap cell', async () => {
    const { host } = await renderExplorer()
    const tile = [...host.querySelectorAll('svg g')].find(
      (g) => g.querySelector('title')?.textContent.startsWith('api:') === true,
    )

    await rightClick(must(tile, 'tile of api'))

    expect((await openMenu()).getAttribute('aria-label')).toBe('Actions for api')
  })

  it('moves the findings of a folder to the Trash as Cleanup jobs', async () => {
    const { host, calls } = await renderExplorer()

    await rightClick(row(host, 'web'))
    await act$(() => menuItem(document.body, 'Move 2 folders to Trash').click())

    await vi.waitFor(() => expect(ops(calls)).toContain('start_jobs'))
    expect(bodies(calls, 'start_jobs')[0]).toEqual({
      items: [
        { path: `${ROOT}/web/node_modules`, action: 'trash' },
        { path: `${ROOT}/web/packages/ui/node_modules`, action: 'trash' },
      ],
    })
  })

  it('shows the findings in Cleanup, filtered to that folder', async () => {
    const { host, router } = await renderExplorer()

    await rightClick(row(host, 'web'))
    await act$(() => menuItem(document.body, 'Show in Cleanup').click())

    await vi.waitFor(() => expect(router.state.location.pathname).toBe('/cleanup'))
    expect(router.state.location.search).toEqual({ project: `${ROOT}/web` })
  })

  it('finds duplicates in the folder', async () => {
    const { host, router } = await renderExplorer()

    await rightClick(row(host, 'api'))
    await act$(() => menuItem(document.body, 'Find duplicates here').click())

    await vi.waitFor(() => expect(router.state.location.pathname).toBe('/duplicates'))
    expect(router.state.location.search).toEqual({ root: `${ROOT}/api` })
  })

  it('plans the uninstall of an app bundle in Apps', async () => {
    const { host, router } = await renderExplorer()

    await rightClick(row(host, 'Fixture App.app'))
    const menu = await openMenu()
    expect(names(menu)).toEqual(['Plan uninstall in Apps', ...FOLDER, 'Move to Trash…'])
    await act$(() => menuItem(menu, 'Plan uninstall in Apps').click())

    await vi.waitFor(() => expect(router.state.location.pathname).toBe('/apps'))
    expect(router.state.location.search).toEqual({ path: `${ROOT}/Fixture App.app` })
  })

  it('offers only Reveal, Copy path, and Move to Trash for a file', async () => {
    const { host } = await renderExplorer()

    await rightClick(row(host, 'notes.txt'))

    expect(names(await openMenu())).toEqual([
      'Reveal in file manager',
      'Copy path',
      'Move to Trash…',
    ])
  })
})
