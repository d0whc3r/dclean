// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'

import { FolderBrowser } from './FolderBrowser'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

// The folder list for each request body.
const lists: Record<string, unknown> = {
  '{"path":null}': {
    path: '/home/me',
    parent: '/home',
    folders: [
      { name: 'locked', path: '/home/me/locked', readable: false },
      { name: 'src', path: '/home/me/src', readable: true },
    ],
  },
  '{"path":"/home/me/src"}': { path: '/home/me/src', parent: '/home/me', folders: [] },
}

afterEach(() => vi.unstubAllGlobals())

/** Waits inside `act` until `check` passes: a fixed sleep loses the race on a busy machine. */
async function until(check: () => void) {
  await act(() => vi.waitFor(check))
}

it('opens a readable folder and picks the folder it shows', async () => {
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>((_url, init) =>
      Promise.resolve(
        new Response(JSON.stringify(lists[typeof init?.body === 'string' ? init.body : ''])),
      ),
    ),
  )
  const onPick = vi.fn<(path: string) => void>()
  const container = document.createElement('div')
  document.body.append(container)
  const root = createRoot(container)

  act(() =>
    root.render(
      <QueryClientProvider client={new QueryClient()}>
        <FolderBrowser start={null} onPick={onPick} />
      </QueryClientProvider>,
    ),
  )
  await until(() => expect(container.querySelectorAll('li button')).toHaveLength(2))

  const buttons = [...container.querySelectorAll<HTMLButtonElement>('li button')]
  expect(buttons.map((b) => [b.textContent, b.disabled])).toEqual([
    ['locked', true],
    ['src', false],
  ])
  act(() => buttons[1]?.click())
  await until(() => expect(container.textContent).toContain('No folders here.'))

  const use = [...container.querySelectorAll('button')].find(
    (b) => b.textContent === 'Use this folder',
  )
  act(() => use?.click())
  expect(onPick).toHaveBeenCalledWith('/home/me/src')

  act(() => root.unmount())
  container.remove()
})
