// @vitest-environment happy-dom
import type { Candidate, GitReport } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'

import { Inspector } from './Inspector'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const CANDIDATE: Candidate = {
  path: '/p/web/build',
  size: 1024 ** 2,
  logical_bytes: 0,
  reclaimable_bytes: 0,
  estimated: false,
  size_notes: [],
  rule_id: 'node',
  rule_name: 'Node.js',
  ecosystem: 'js',
  safety: 'safe',
  marker: 'package.json',
  clean_cmd: null,
  docs_url: null,
  items: [],
  restore: 'npm run build',
  report_only: false,
  project: '/p/web',
  group: { key: '/p/web', name: '', source: 'marker', checkout: null, reason: null },
  guard: null,
}

const DIRTY: GitReport = {
  state: { kind: 'checked', root: '/p/web', changed: 0, untracked: 3, stashes: 0, unpushed: 0 },
  work: '3 untracked files',
}

/** The answer of `git_state` with `report`. */
const answer = (report: GitReport | null) => () => new Response(JSON.stringify(report))

/** A `git_state` answer that fails with an AppError. */
function broken() {
  return new Response(JSON.stringify({ message: 'git_state broke' }), { status: 500 })
}

afterEach(() => {
  vi.unstubAllGlobals()
  document.body.replaceChildren()
})

/** Renders the Cleanup inspector of `CANDIDATE`, with `gitState` as the answer of `git_state`. */
async function render(gitState: () => Response, onTrash: () => void) {
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>((url) =>
      Promise.resolve(url === '/api/git_state' ? gitState() : new Response('[]')),
    ),
  )
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  await act(async () => {
    root.render(
      <QueryClientProvider client={new QueryClient()}>
        <Inspector
          open
          onClose={() => {}}
          candidate={CANDIDATE}
          busy={false}
          onTrash={onTrash}
          onRun={() => {}}
          onIgnore={() => {}}
          onProtect={() => {}}
          onExplore={() => {}}
          onDelete={() => {}}
        />
      </QueryClientProvider>,
    )
    await new Promise((resolve) => {
      setTimeout(resolve, 20)
    })
  })
  return host
}

async function click(button: HTMLElement | undefined) {
  await act(async () => {
    button?.click()
    await new Promise((resolve) => {
      setTimeout(resolve, 20)
    })
  })
}

function findButton(name: string): HTMLButtonElement | undefined {
  return [...document.querySelectorAll('button')].find((b) => b.textContent === name)
}

it('shows the git state of the selected folder and its checkout', async () => {
  const host = await render(answer(DIRTY), () => {})
  await vi.waitFor(() => {
    const note = host.querySelector('[role="note"][aria-label="Git state"]')
    expect(note?.textContent).toContain('Git: 3 untracked files.')
    expect(note?.textContent).toContain('/p/web')
  })
})

it('shows no git state for a folder outside a checkout', async () => {
  const host = await render(answer(null), () => {})
  expect(host.querySelector('[aria-label="Git state"]')).toBeNull()
})

it('asks before it trashes a checkout with work, and names the work', async () => {
  const onTrash = vi.fn<() => void>()
  await render(answer(DIRTY), onTrash)
  await click(findButton('Move to Trash'))
  expect(onTrash).not.toHaveBeenCalled()
  const dialog = document.querySelector('[role="alertdialog"]')
  expect(dialog?.textContent).toContain('3 untracked files')

  const confirm = [...(dialog?.querySelectorAll('button') ?? [])].find(
    (b) => b.textContent === 'Move to Trash',
  )
  await click(confirm)
  expect(onTrash).toHaveBeenCalledOnce()
})

it('trashes a folder with no Git work without asking', async () => {
  const onTrash = vi.fn<() => void>()
  await render(answer({ ...DIRTY, work: null }), onTrash)
  await click(findButton('Move to Trash'))
  expect(onTrash).toHaveBeenCalledOnce()
  expect(document.querySelector('[role="alertdialog"]')).toBeNull()
})

it('asks when the git state cannot be read, and says why', async () => {
  const onTrash = vi.fn<() => void>()
  await render(broken, onTrash)
  await click(findButton('Move to Trash'))
  expect(onTrash).not.toHaveBeenCalled()
  expect(document.querySelector('[role="alertdialog"]')?.textContent).toContain(
    'the Git state is unknown: git_state broke',
  )
})
