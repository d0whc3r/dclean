// @vitest-environment happy-dom
import type { ContainerEngine, ItemList } from '@dclean/api'
import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'

import { BOXES, cache, menuItems, render } from './cache-harness'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const api = vi.hoisted(() => ({
  listJobs: vi.fn(() => Promise.resolve([])),
  revealPath: vi.fn(() => Promise.resolve(null)),
  listItems: vi.fn((_path: string): Promise<ItemList[]> => Promise.resolve([])),
}))
vi.mock('@dclean/api', () => ({ api }))
const toast = vi.hoisted(() => vi.fn())
vi.mock('sonner', () => ({
  toast: Object.assign(toast, { error: toast, loading: toast, success: toast }),
}))

const ENGINE: ContainerEngine = {
  cli: 'podman',
  name: 'podman',
  endpoint: 'unix:///Users/me/.local/share/containers/podman/machine/podman.sock',
  state: 'unavailable',
  categories: [],
  clean_args: null,
}

afterEach(() => {
  document.body.replaceChildren()
  vi.clearAllMocks()
})

it('every cache row has actions', async () => {
  const folder = render(cache())
  expect(folder.textContent).toContain('Trash')
  expect(await menuItems(folder, 'pip cache')).toEqual([
    'Open in Explorer',
    'Show in folder',
    'Copy path',
  ])
  document.body.replaceChildren()

  const vm = render(
    cache({
      path: '/home/u/.lima',
      rule_name: 'Lima instances',
      report_only: true,
      manual_cmd: 'limactl delete <instance>',
    }),
  )
  expect(vm.textContent).not.toContain('Trash')
  expect(await menuItems(vm, 'Lima instances')).toEqual([
    'Open in Explorer',
    'Show in folder',
    'Copy path',
    'Copy command',
  ])
  document.body.replaceChildren()

  // An engine is no folder: only its command, which dclean does not run while it is stopped.
  const engine = render(
    cache({
      path: 'podman://podman',
      rule_name: 'Podman unused objects',
      manual_cmd: 'podman system prune',
      guard: { kind: 'container_engine', ...ENGINE },
    }),
  )
  expect(await menuItems(engine, 'Podman unused objects')).toEqual(['Copy command'])
})

it('opens a cache folder in the Explorer', async () => {
  const onExplore = vi.fn<(path: string) => void>()
  const host = render(cache(), onExplore)
  await menuItems(host, 'pip cache')
  const item = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
    (i) => i.textContent === 'Open in Explorer',
  )
  await act(async () => {
    item?.click()
    await Promise.resolve()
  })
  expect(onExplore).toHaveBeenCalledWith('/home/u/.cache/pip')
})

it('shows the error when the folder cannot be shown', async () => {
  api.revealPath.mockRejectedValueOnce(new Error('/home/u/.cache/pip no longer exists'))
  const host = render(cache())
  await menuItems(host, 'pip cache')
  const show = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
    (i) => i.textContent === 'Show in folder',
  )
  await act(async () => {
    show?.click()
    await new Promise((resolve) => {
      setTimeout(resolve, 0)
    })
  })
  expect(api.revealPath).toHaveBeenCalledWith('/home/u/.cache/pip')
  expect(toast).toHaveBeenCalledWith(
    'The folder was not shown: /home/u/.cache/pip no longer exists',
  )
})

it('shows Remove one in the action column of a row without Run or Trash', async () => {
  const host = render(BOXES)
  expect(host.textContent).not.toContain('Trash')
  expect(host.textContent).not.toContain('Run')
  expect(host.textContent).toContain('Remove one…')
  expect(await menuItems(host, 'Vagrant boxes')).toEqual([
    'Open in Explorer',
    'Show in folder',
    'Copy path',
  ])
  document.body.replaceChildren()

  // A row with a main action keeps Remove one in its menu.
  const folder = render(cache({ items: BOXES.items }))
  expect(folder.querySelector('button')?.textContent).toBe('Trash')
  expect(await menuItems(folder, 'pip cache')).toEqual([
    'Open in Explorer',
    'Show in folder',
    'Copy path',
    'Remove one…',
  ])
})
