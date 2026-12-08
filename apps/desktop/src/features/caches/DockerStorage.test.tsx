// @vitest-environment happy-dom
import type { DockerState, DockerStorage } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, it, vi } from 'vitest'

import { DockerPanel, DockerStorageView } from './DockerStorage'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const MB = 1_000_000
const LOCAL = 'unix:///var/run/docker.sock'

const OK: DockerStorage = {
  state: 'ok',
  endpoint: LOCAL,
  categories: [
    { kind: 'images', count: 7, active: 2, size_bytes: 3341 * MB, reclaimable_bytes: 1214 * MB },
    { kind: 'containers', count: 3, active: 1, size_bytes: 0, reclaimable_bytes: 0 },
    { kind: 'volumes', count: 4, active: 1, size_bytes: 503 * MB, reclaimable_bytes: 402 * MB },
    {
      kind: 'build_cache',
      count: 21,
      active: 0,
      size_bytes: 1070 * MB,
      reclaimable_bytes: 1070 * MB,
    },
  ],
  reclaimable_bytes: 2284 * MB,
}

const api = vi.hoisted(() => ({ dockerStorage: vi.fn<() => Promise<DockerStorage>>() }))
// The failure copy checks `instanceof ApiError`; a plain error is not one.
vi.mock('@dclean/api', () => ({ api, ApiError: class extends Error {} }))

function render(node: ReactNode) {
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  const client = new QueryClient()
  act(() => {
    root.render(<QueryClientProvider client={client}>{node}</QueryClientProvider>)
  })
  return { host, unmount: () => act(() => root.unmount()) }
}

it('shows the categories, the source, and the engine estimate without volumes', () => {
  const { host, unmount } = render(<DockerStorageView storage={OK} />)
  const text = host.textContent

  expect(text).toContain('About 2.1 GiB reclaimable by the engine estimate, without volumes')
  expect(text).toContain(`from ${LOCAL} through docker system df, apart from the host disk usage`)
  const rows = [...host.querySelectorAll('tbody tr')].map((row) => row.textContent)
  expect(rows).toEqual([
    'Images723.1 GiB1.1 GiB',
    'Containers310 B0 B',
    'Volumespossible user data41479.7 MiB383.4 MiB, not counted',
    'Build cache2101020.4 MiB1020.4 MiB',
  ])
  unmount()
})

it.each<[DockerState, string]>([
  ['missing_cli', 'No docker command is on the PATH'],
  ['engine_unavailable', `The Docker engine at ${LOCAL} is stopped or refuses access`],
  ['timeout', `The Docker engine at ${LOCAL} did not answer within the time limit`],
  ['unsupported', 'printed output that dclean cannot read'],
  ['remote', `uses the remote engine ${LOCAL}. dclean reads only a local engine`],
])('gives the %s state its own message', (state, message) => {
  const storage = { state, endpoint: LOCAL, categories: [], reclaimable_bytes: 0 }
  const { host, unmount } = render(<DockerStorageView storage={storage} />)

  expect(host.querySelector('[role="status"]')?.textContent).toContain(message)
  expect(host.querySelector('table')).toBeNull()
  unmount()
})

it('reads the engine only when the user asks', async () => {
  api.dockerStorage.mockResolvedValue(OK)
  const { host, unmount } = render(<DockerPanel />)

  expect(api.dockerStorage).not.toHaveBeenCalled()
  const button = [...host.querySelectorAll('button')].find(
    (b) => b.textContent === 'Read Docker engine',
  )
  await act(async () => {
    button?.click()
    await vi.waitFor(() => expect(host.querySelector('table')).not.toBeNull())
  })
  expect(api.dockerStorage).toHaveBeenCalledOnce()
  unmount()
})

it('shows a failure when the read fails', async () => {
  api.dockerStorage.mockRejectedValue(new Error('socket closed'))
  const { host, unmount } = render(<DockerPanel />)

  const button = [...host.querySelectorAll('button')].find(
    (b) => b.textContent === 'Read Docker engine',
  )
  await act(async () => {
    button?.click()
    await vi.waitFor(() => expect(host.querySelector('[role="alert"]')).not.toBeNull())
  })
  expect(host.textContent).toContain('dclean could not read Docker')
  unmount()
})
