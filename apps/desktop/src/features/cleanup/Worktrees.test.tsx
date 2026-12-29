// @vitest-environment happy-dom
import type { Worktree, WorktreeState } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { expectGone, expectLive, placeOf, rowWith } from '@/components/data-table/gone-row'

import { Worktrees } from './Worktrees'

const api = vi.hoisted(() => ({
  listWorktrees: vi.fn(),
  checkWorktreePrs: vi.fn(),
  cleanWorktrees: vi.fn(),
}))
const navigate = vi.hoisted(() => vi.fn())
vi.mock('@dclean/api', () => ({ api }))
vi.mock('@tanstack/react-router', () => ({ useNavigate: () => navigate }))

// happy-dom lays out nothing, so the table shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    measureElement: () => {},
  }),
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function worktree(name: string, state: WorktreeState, label: string, evidence: string): Worktree {
  return {
    path: `/p/${name}`,
    branch: name,
    head: 'a'.repeat(40),
    repo: '/p/main',
    git_dir: '/p/main/.git',
    size: 1024 ** 2,
    state,
    label,
    cleanable: state === 'integrated' || state === 'pr_merged',
    evidence,
    dev: 1,
    ino: 2,
  }
}

const DONE = worktree('done', 'integrated', 'Integrated', 'HEAD is in origin/HEAD')
const WIP = worktree('wip', 'not_pushed', 'Not pushed', 'commits that no remote has: 2')
const TOPIC = worktree(
  'topic',
  'pushed',
  'Pushed',
  'a remote has its commits, but origin/HEAD does not',
)

const roots: Root[] = []

async function render(rows: Worktree[]) {
  api.listWorktrees.mockResolvedValue(rows)
  const host = document.createElement('div')
  document.body.append(host)
  act(() => {
    const root = createRoot(host)
    roots.push(root)
    root.render(
      <QueryClientProvider client={new QueryClient()}>
        <Worktrees />
      </QueryClientProvider>,
    )
  })
  await until(() => expect(document.body.textContent).toContain(`${rows.length} linked`))
}

/** Waits inside `act` until `check` passes, so the queries and mutations settle. */
async function until(check: () => void) {
  await act(() => vi.waitFor(check))
}

function box(path: string): HTMLElement {
  const found = document.querySelector<HTMLElement>(`[aria-label="Select ${path}"]`)
  if (found === null) {
    throw new Error(`no checkbox for ${path}`)
  }
  return found
}

function button(text: string): HTMLButtonElement {
  const found = [...document.querySelectorAll('button')].find((b) => b.textContent?.includes(text))
  if (found === undefined) {
    throw new Error(`no button ${text}`)
  }
  return found
}

afterEach(() => {
  // A popup lives outside its root, so each root unmounts before the body empties.
  act(() => roots.splice(0).forEach((root) => root.unmount()))
  document.body.innerHTML = ''
  vi.clearAllMocks()
})

describe('Worktrees', () => {
  it('shows the state and evidence of each worktree, and lets only a finished one be picked', async () => {
    await render([DONE, WIP])
    const text = document.body.textContent ?? ''
    expect(text).toContain('2 linked worktrees')
    expect(text).toContain('Integrated')
    expect(text).toContain('HEAD is in origin/HEAD')
    expect(text).toContain('Not pushed')
    expect(text).toContain('commits that no remote has: 2')
    expect(box('/p/done').getAttribute('aria-disabled')).not.toBe('true')
    expect(box('/p/wip').getAttribute('aria-disabled')).toBe('true')
    // The checkbox is a span, so only its `data-disabled` classes fade it.
    expect(box('/p/wip').dataset.disabled).toBeDefined()
    expect(box('/p/wip').className).toContain('data-disabled:opacity-50')
    expect(box('/p/wip').className).toContain('data-disabled:cursor-not-allowed')
  })

  it('reads the pull requests only on Check PRs', async () => {
    await render([TOPIC])
    expect(api.checkWorktreePrs).not.toHaveBeenCalled()
    api.checkWorktreePrs.mockResolvedValue([
      {
        ...TOPIC,
        state: 'pr_merged',
        label: 'PR merged',
        cleanable: true,
        evidence: 'pull request #7 is merged: https://x/7',
      },
    ])
    act(() => button('Check PRs').click())
    await until(() => expect(document.body.textContent).toContain('PR merged'))
    expect(api.checkWorktreePrs).toHaveBeenCalledOnce()
    expect(document.body.textContent).toContain('pull request #7 is merged')
  })

  it('confirms with the evidence and keeps the branch unless the user ticks it', async () => {
    await render([DONE, WIP])
    api.cleanWorktrees.mockResolvedValue([
      { path: DONE.path, ok: true, freed_bytes: DONE.size, error: null },
    ])
    act(() => box('/p/done').click())
    act(() => button('Remove 1 selected').click())
    const dialog = document.querySelector('[role="alertdialog"]')
    expect(dialog?.textContent).toContain('HEAD is in origin/HEAD')
    expect(dialog?.textContent).not.toContain('commits that no remote has')
    const branch = dialog?.querySelector('[role="checkbox"]')
    expect(branch?.getAttribute('aria-checked')).toBe('false')
    act(() => button('Remove worktrees').click())
    await until(() => expect(api.cleanWorktrees).toHaveBeenCalled())
    expect(api.cleanWorktrees).toHaveBeenCalledWith(['/p/done'], false)
  })

  it('hides a state level with its toggle, and Clear filters shows it again', async () => {
    await render([DONE, WIP, TOPIC])
    expect(button('Can go').textContent).toContain('1')
    expect(button('Local work').getAttribute('aria-pressed')).toBe('true')
    act(() => button('Local work').click())
    expect(document.querySelector('[aria-label="Select /p/wip"]')).toBeNull()
    expect(box('/p/done')).toBeTruthy()
    expect(box('/p/topic')).toBeTruthy()
    act(() => button('Clear filters').click())
    expect(box('/p/wip')).toBeTruthy()
  })

  it('shows only the worktrees of the repository that the filter picks', async () => {
    const other = { ...WIP, path: '/q/other', repo: '/q/second' }
    await render([DONE, other])
    act(() =>
      document.querySelector<HTMLElement>('[role="combobox"][aria-label="Repository"]')?.click(),
    )
    const option = [...document.querySelectorAll<HTMLElement>('[role="option"]')].find(
      (o) => o.textContent === 'second (1)',
    )
    act(() => option?.click())
    expect(box('/q/other')).toBeTruthy()
    expect(document.querySelector('[aria-label="Select /p/done"]')).toBeNull()
  })

  it('selects each finished worktree shown, never one that is not finished', async () => {
    const done2 = { ...DONE, path: '/p/done2' }
    await render([DONE, done2, WIP])
    expect(
      [...document.querySelectorAll('button')].some((b) => b.textContent?.startsWith('Remove')),
    ).toBe(false)
    act(() => button('Select 2 finished').click())
    expect(box('/p/done').getAttribute('aria-checked')).toBe('true')
    expect(box('/p/done2').getAttribute('aria-checked')).toBe('true')
    expect(box('/p/wip').getAttribute('aria-checked')).not.toBe('true')
    expect(document.body.textContent).toContain('2 selected')
  })

  it('shows the selection bar while worktrees are selected, and Clear empties it', async () => {
    await render([DONE, WIP])
    act(() => box('/p/done').click())
    expect(document.body.textContent).toContain('1 selected, 1.0 MiB on disk')
    expect(button('Remove 1 selected')).toBeTruthy()
    const clear = [...document.querySelectorAll('button')].find((b) => b.textContent === 'Clear')
    act(() => clear?.click())
    expect(document.body.textContent).not.toContain('1 selected')
    expect(box('/p/done').getAttribute('aria-checked')).not.toBe('true')
  })
})

const OTHER = { ...worktree('other', 'pushed', 'Pushed', 'a remote has it'), repo: '/p/side' }
const ALL_OPEN = ['group:main', '/p/done', '/p/wip', 'group:side', '/p/other']

/** Each row in order: `group:<name>` for a group header, else the path of the worktree. */
function shownRows(): string[] {
  return [...document.querySelectorAll('[role="row"]')].flatMap((row) => {
    if (row.hasAttribute('aria-expanded')) {
      return [`group:${row.querySelector('.font-medium')?.textContent ?? ''}`]
    }
    const pick = row.querySelector('[aria-label^="Select /"]')
    return pick === null ? [] : [pick.getAttribute('aria-label')?.slice('Select '.length) ?? '']
  })
}

/** Clicks the control with the accessible name `label`. */
function press(label: string) {
  const found = document.querySelector<HTMLElement>(`[aria-label="${label}"]`)
  if (found === null) {
    throw new Error(`no control ${label}`)
  }
  act(() => found.click())
}

describe('Worktree groups', () => {
  it('keeps a removed worktree in its place, disabled, and out of the group total', async () => {
    const big = { ...DONE, path: '/p/big', size: 2 * 1024 ** 2 }
    await render([big, DONE])
    const place = placeOf('/p/done')
    api.cleanWorktrees.mockResolvedValue([
      { path: big.path, ok: true, freed_bytes: big.size, error: null },
    ])
    api.listWorktrees.mockResolvedValue([DONE])
    act(() => box('/p/big').click())
    act(() => button('Remove 1 selected').click())
    act(() => button('Remove worktrees').click())
    await until(() => expectGone(rowWith('/p/big'), 'Removed'))

    expect(placeOf('/p/done')).toBe(place)
    expectLive(rowWith('/p/done'))
    expect(document.querySelector('[role="row"][aria-expanded]')?.textContent).toContain(
      '1 worktree',
    )
    expect(document.body.textContent).not.toContain('1 selected')
  })

  it('starts grouped by repository, with each worktree under the header of its group', async () => {
    await render([DONE, WIP, OTHER])
    expect(document.querySelector('[aria-label="Group by"]')?.textContent).toContain(
      'Group by repository',
    )
    expect(shownRows()).toEqual(ALL_OPEN)
    const header = document.querySelector('[role="row"][aria-expanded]')
    expect(header?.textContent).toContain('2 worktrees')
    expect(header?.textContent).toContain('1 Can go')
  })

  it('collapses one group alone, and expands it again', async () => {
    await render([DONE, WIP, OTHER])
    press('Collapse main')
    expect(shownRows()).toEqual(['group:main', 'group:side', '/p/other'])
    press('Expand main')
    expect(shownRows()).toEqual(ALL_OPEN)
  })

  it('collapses every group with Collapse all, and Expand all shows them again', async () => {
    await render([DONE, WIP, OTHER])
    press('Collapse all groups')
    expect(shownRows()).toEqual(['group:main', 'group:side'])
    press('Expand all groups')
    expect(shownRows()).toEqual(ALL_OPEN)
  })

  it('selects the finished worktrees of a group from its header, never one that is not', async () => {
    await render([DONE, WIP, OTHER])
    press('Select the finished worktrees of main')
    expect(box('/p/done').getAttribute('aria-checked')).toBe('true')
    expect(box('/p/wip').getAttribute('aria-checked')).not.toBe('true')
    expect(document.body.textContent).toContain('1 selected')
  })

  it('opens a worktree folder in Explorer', async () => {
    navigate.mockClear()
    await render([DONE, WIP])
    press('Open /p/done in Explorer')
    expect(navigate).toHaveBeenCalledWith({ to: '/explorer', search: { path: '/p/done' } })
  })
})
