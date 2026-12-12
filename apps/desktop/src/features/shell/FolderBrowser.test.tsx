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
  '{"path":"/Volumes/Backup"}': { path: '/Volumes/Backup', parent: '/Volumes', folders: [] },
}

const volumes = [
  { mount: '/', name: '/', total_bytes: 500 * 2 ** 30, free_bytes: 100 * 2 ** 30 },
  { mount: '/Volumes/Backup', name: 'Backup', total_bytes: 2 ** 40, free_bytes: 2 ** 39 },
]

/**
 * Answers `list_volumes` with `volumes`, or with a failure when `volumeError` is set, and
 * `list_folders` with the list of its body.
 */
function stubServer(volumeError?: string) {
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>((url, init) => {
      // The client calls `fetch` with the URL as a string.
      const body = typeof init?.body === 'string' ? init.body : ''
      if (url === '/api/list_volumes' && volumeError !== undefined) {
        const error = JSON.stringify({ message: volumeError })
        return Promise.resolve(new Response(error, { status: 500 }))
      }
      const answer = url === '/api/list_volumes' ? volumes : lists[body]
      return Promise.resolve(new Response(JSON.stringify(answer)))
    }),
  )
}

afterEach(() => vi.unstubAllGlobals())

/** Waits inside `act` until `check` passes: a fixed sleep loses the race on a busy machine. */
async function until(check: () => void) {
  await act(() => vi.waitFor(check))
}

/** Renders the folder browser at the home folder; returns the container and its unmount. */
function mount(onPick: (path: string) => void) {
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
  return {
    container,
    unmount: () => {
      act(() => root.unmount())
      container.remove()
    },
  }
}

const FOLDERS = 'ul[aria-label="Folders"] li button'
const VOLUMES = 'ul[aria-label="Volumes"] li button'

it('opens a readable folder and picks the folder it shows', async () => {
  stubServer()
  const onPick = vi.fn<(path: string) => void>()
  const { container, unmount } = mount(onPick)
  await until(() => expect(container.querySelectorAll(FOLDERS)).toHaveLength(2))

  const buttons = [...container.querySelectorAll<HTMLButtonElement>(FOLDERS)]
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

  unmount()
})

it('lists the volumes and opens the mount point of one', async () => {
  stubServer()
  const onPick = vi.fn<(path: string) => void>()
  const { container, unmount } = mount(onPick)
  await until(() => expect(container.querySelectorAll(VOLUMES)).toHaveLength(2))

  const buttons = [...container.querySelectorAll<HTMLButtonElement>(VOLUMES)]
  expect(buttons.map((b) => [b.title, b.textContent])).toEqual([
    ['/', '/100.0 GiB free of 500.0 GiB'],
    ['/Volumes/Backup', 'Backup512.0 GiB free of 1.0 TiB'],
  ])
  act(() => buttons[1]?.click())
  await until(() => expect(container.textContent).toContain('No folders here.'))
  expect(buttons[1]?.getAttribute('aria-current')).toBe('location')

  const use = [...container.querySelectorAll('button')].find(
    (b) => b.textContent === 'Use this folder',
  )
  act(() => use?.click())
  expect(onPick).toHaveBeenCalledWith('/Volumes/Backup')

  unmount()
})

it('shows the error of the volume list', async () => {
  stubServer('cannot read the mount table')
  const { container, unmount } = mount(() => {})
  await until(() =>
    expect(container.querySelector('[role="alert"]')?.textContent).toContain(
      'cannot read the mount table',
    ),
  )

  expect(container.querySelectorAll(FOLDERS)).toHaveLength(2)

  unmount()
})
