// @vitest-environment happy-dom
import type { FolderEntry } from '@dclean/api'
import { afterEach, describe, expect, it, vi } from 'vitest'

import {
  ROOT,
  type Answer,
  act$,
  bodies,
  button,
  failure,
  must,
  names,
  openMenu,
  ops,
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

const NPM = '/home/u/.npm'

const LIVE: FolderEntry[] = [
  { name: '_cacache', path: `${NPM}/_cacache`, size: 300 * 1024 ** 2, is_dir: true },
  { name: 'update.log', path: `${NPM}/update.log`, size: 4096, is_dir: false },
]

/** The Explorer at the npm cache, which the last scan does not have. */
function renderLive(listFolder: Answer = () => LIVE) {
  return renderExplorer(null, [], {
    at: `/explorer?path=${encodeURIComponent(NPM)}`,
    answers: {
      entry_at: failure(`${NPM} is not in the last scan`),
      list_folder: listFolder,
    },
  })
}

function dialog(): HTMLElement {
  return must(document.querySelector<HTMLElement>('[role="alertdialog"]'), 'dialog')
}

async function chooseTrash(host: HTMLElement, name: string, item: string) {
  await rightClick(row(host, name))
  const menu = await openMenu()
  expect(names(menu)).toContain(item)
  const found = [...menu.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
    (i) => i.textContent.trim() === item,
  )
  await act$(() => must(found, item).click())
  return vi.waitFor(dialog)
}

describe('a folder outside the last scan', () => {
  it('shows a live folder outside the scan', async () => {
    const { host, calls, router } = await renderLive()

    await vi.waitFor(() => expect(row(host, '_cacache')).toBeTruthy())
    expect(bodies(calls, 'list_folder')).toEqual([{ path: NPM }])
    expect(host.textContent).toContain('outside the last scan')
    const crumbs = must(host.querySelector('nav[aria-label="Path"]'), 'crumbs')
    expect(crumbs.textContent).toBe('/homeu.npm')

    await act$(() => button(row(host, '_cacache'), 'Actions for _cacache').click())
    const menu = await openMenu()
    expect(names(menu)).toContain('Reveal in file manager')
    expect(names(menu)).toContain('Copy path')
    expect(names(menu).at(-1)).toBe('Move to Trash…')
    const open = [...menu.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (i) => i.textContent.trim() === 'Open in Explorer',
    )
    await act$(() => must(open, 'Open in Explorer').click())

    await vi.waitFor(() =>
      expect(router.state.location.search).toEqual({ path: `${NPM}/_cacache` }),
    )
  })

  it('shows the error of a missing live folder', async () => {
    const { host } = await renderLive(failure(`${NPM} does not exist`))

    await vi.waitFor(() => expect(host.textContent).toContain(`${NPM} does not exist`))
    expect(host.textContent).toContain('This folder cannot be read')
  })
})

describe('Move to Trash for any entry', () => {
  it('moves any folder to the Trash after a confirmation', async () => {
    const { host, calls } = await renderLive()
    await vi.waitFor(() => expect(row(host, '_cacache')).toBeTruthy())

    const confirm = await chooseTrash(host, '_cacache', 'Move to Trash…')
    expect(confirm.textContent).toContain(`${NPM}/_cacache`)
    expect(confirm.textContent).toContain('300')
    await act$(() => button(confirm, 'Move to Trash').click())

    await vi.waitFor(() => expect(ops(calls)).toContain('start_jobs'))
    expect(bodies(calls, 'start_jobs')[0]).toEqual({
      items: [{ path: `${NPM}/_cacache`, action: 'entry' }],
    })
  })

  it('moves a file of the scan that holds no finding', async () => {
    const { host, calls } = await renderExplorer()

    const confirm = await chooseTrash(host, 'notes.txt', 'Move to Trash…')
    await act$(() => button(confirm, 'Move to Trash').click())

    await vi.waitFor(() => expect(ops(calls)).toContain('start_jobs'))
    expect(bodies(calls, 'start_jobs')[0]).toEqual({
      items: [{ path: `${ROOT}/notes.txt`, action: 'entry' }],
    })
  })

  it('names the Git work of a checkout in the confirmation', async () => {
    const answers = {
      git_state: () => ({
        state: { kind: 'unknown', root: `${ROOT}/web`, reason: 'git status failed' },
        work: 'the Git state is unknown: git status failed',
      }),
    }
    const { host } = await renderExplorer(null, [], { answers })

    const confirm = await chooseTrash(host, 'web', 'Move the whole folder to Trash…')
    await vi.waitFor(() =>
      expect(confirm.textContent).toContain('Git: the Git state is unknown: git status failed.'),
    )
    expect(button(confirm, 'Move to Trash').disabled).toBe(false)
  })

  it('explorer trash waits for the git state', async () => {
    // The read of the Git state never ends.
    const answers = { git_state: () => new Promise<Response>(() => {}) }
    const { host, calls } = await renderExplorer(null, [], { answers })

    const confirm = await chooseTrash(host, 'web', 'Move the whole folder to Trash…')
    expect(confirm.textContent).toContain('Reading the Git state…')
    const move = button(confirm, 'Move to Trash')
    expect(move.disabled).toBe(true)
    await act$(() => move.click())
    expect(ops(calls)).not.toContain('start_jobs')
  })

  it('explorer trash says why the git state is unknown when the read fails', async () => {
    const answers = { git_state: failure('git_state broke') }
    const { host } = await renderExplorer(null, [], { answers })

    const confirm = await chooseTrash(host, 'web', 'Move the whole folder to Trash…')
    await vi.waitFor(() =>
      expect(confirm.textContent).toContain('the Git state is unknown: git_state broke'),
    )
  })

  it('cancel starts no job', async () => {
    const { host, calls } = await renderExplorer()

    const confirm = await chooseTrash(host, 'web', 'Move the whole folder to Trash…')
    expect(confirm.textContent).toContain('2 findings')
    await act$(() => button(confirm, 'Cancel').click())

    await vi.waitFor(() => expect(document.querySelector('[role="alertdialog"]')).toBeNull())
    expect(ops(calls)).not.toContain('start_jobs')
  })
})
