// @vitest-environment happy-dom
import type { Worktree, WorktreeState } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { Worktrees } from './Worktrees'

const api = vi.hoisted(() => ({
  listWorktrees: vi.fn(),
  checkWorktreePrs: vi.fn(),
  cleanWorktrees: vi.fn(),
}))
vi.mock('@dclean/api', () => ({ api }))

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

async function render(rows: Worktree[]) {
  api.listWorktrees.mockResolvedValue(rows)
  const host = document.createElement('div')
  document.body.append(host)
  act(() => {
    createRoot(host).render(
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
})
