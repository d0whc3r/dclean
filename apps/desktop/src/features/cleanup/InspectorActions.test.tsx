// @vitest-environment happy-dom
import type { Candidate } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'

import { InspectorActions } from './InspectorActions'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const CANDIDATE: Candidate = {
  path: '/p/web/node_modules',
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
  restore: 'npm install',
  report_only: false,
  project: '/p/web',
  group: { key: '/p/web', name: '', source: 'marker', checkout: null, reason: null },
  guard: null,
}

function noop() {}

afterEach(() => vi.unstubAllGlobals())

it('reveals the path in the file manager and shows a refusal without other changes', async () => {
  const bodies: string[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>((url, init) => {
      if (url === '/api/reveal_path') {
        bodies.push(typeof init?.body === 'string' ? init.body : '')
        const message = `${CANDIDATE.path} no longer exists`
        return Promise.resolve(new Response(JSON.stringify({ message }), { status: 500 }))
      }
      return Promise.resolve(new Response('[]'))
    }),
  )
  const actions = {
    onTrash: vi.fn<() => void>(),
    onRun: vi.fn<() => void>(),
    onIgnore: vi.fn<() => void>(),
    onProtect: vi.fn<(project: string) => void>(),
    onExplore: vi.fn<() => void>(),
    onDelete: vi.fn<() => void>(),
  }
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  act(() => {
    root.render(
      <QueryClientProvider client={new QueryClient()}>
        <InspectorActions candidate={CANDIDATE} busy={false} {...actions} />
      </QueryClientProvider>,
    )
  })

  const reveal = [...host.querySelectorAll('button')].find(
    (b) => b.textContent === 'Show in folder',
  )
  await act(async () => {
    reveal?.click()
    await new Promise((resolve) => {
      setTimeout(resolve, 20)
    })
  })

  expect(bodies).toEqual([JSON.stringify({ path: CANDIDATE.path })])
  expect(host.querySelector('[role="alert"]')?.textContent).toBe(
    '/p/web/node_modules no longer exists',
  )
  for (const action of Object.values(actions)) {
    expect(action).not.toHaveBeenCalled()
  }
  act(() => root.unmount())
})

/** The Trash and delete buttons of the actions of `candidate`. */
function buttons(candidate: Candidate) {
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  act(() => {
    root.render(
      <QueryClientProvider client={new QueryClient()}>
        <InspectorActions
          candidate={candidate}
          busy={false}
          onTrash={noop}
          onRun={noop}
          onIgnore={noop}
          onProtect={noop}
          onExplore={noop}
          onDelete={noop}
        />
      </QueryClientProvider>,
    )
  })
  const found = [...host.querySelectorAll('button')].filter((b) =>
    ['Move to Trash', 'Delete permanently'].includes(b.textContent ?? ''),
  )
  act(() => root.unmount())
  return found
}

it('disables the Trash and delete buttons of a kept Xcode entry, with the reason as the title', () => {
  const kept: Candidate = {
    ...CANDIDATE,
    path: '/x/iOS DeviceSupport/17.4 (21E213)',
    project: null,
    group: { key: '/', name: '', source: 'folder', checkout: null, reason: null },
    guard: { kind: 'device_support', family: 'iOS', version: '17.4', newest: true },
  }
  const older: Candidate = {
    ...kept,
    guard: { kind: 'device_support', family: 'iOS', version: '16.4', newest: false },
  }
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>(() => Promise.resolve(new Response('[]'))),
  )

  const keptButtons = buttons(kept)
  const olderButtons = buttons(older)

  expect(keptButtons).toHaveLength(2)
  for (const button of keptButtons) {
    expect(button.disabled).toBe(true)
    expect(button.title).toBe('dclean keeps the newest iOS DeviceSupport version')
  }
  expect(olderButtons.map((b) => b.disabled)).toEqual([false, false])
})

it('opens the artifact folder in Explorer', () => {
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>(() => Promise.resolve(new Response('[]'))),
  )
  const onExplore = vi.fn<() => void>()
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  act(() => {
    root.render(
      <QueryClientProvider client={new QueryClient()}>
        <InspectorActions
          candidate={CANDIDATE}
          busy={false}
          onTrash={noop}
          onRun={noop}
          onIgnore={noop}
          onProtect={noop}
          onExplore={onExplore}
          onDelete={noop}
        />
      </QueryClientProvider>,
    )
  })

  const explore = [...host.querySelectorAll('button')].find(
    (b) => b.textContent === 'Open in Explorer',
  )
  act(() => explore?.click())
  expect(onExplore).toHaveBeenCalledOnce()
  act(() => root.unmount())
})
