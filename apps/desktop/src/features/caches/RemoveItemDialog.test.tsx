// @vitest-environment happy-dom
import type { ItemList } from '@dclean/api'
import { afterEach, expect, it, vi } from 'vitest'

import {
  BOX_LIST,
  BOXES,
  button,
  cache,
  checkbox,
  click,
  MODELS,
  openRemoveOne,
  render,
} from './cache-harness'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const job = vi.hoisted(() => (id: number, path: string) => ({
  id,
  path,
  action: 'command' as const,
  state: 'queued' as const,
  freed_bytes: 0,
  error: null,
  output: [],
}))
const api = vi.hoisted(() => ({
  listJobs: vi.fn(() => Promise.resolve([])),
  revealPath: vi.fn(() => Promise.resolve(null)),
  listItems: vi.fn((_path: string): Promise<ItemList[]> => Promise.resolve([])),
  removeItems: vi.fn((path: string, _table: string, rows: string[][]) =>
    Promise.resolve(rows.map((_, i) => job(7 + i, path))),
  ),
  removeAllItems: vi.fn((path: string, _table: string) => Promise.resolve(job(9, path))),
}))
vi.mock('@dclean/api', () => ({ api }))
const toast = vi.hoisted(() => vi.fn())
vi.mock('sonner', () => ({
  toast: Object.assign(toast, { error: toast, loading: toast, success: toast }),
}))

afterEach(() => {
  document.body.replaceChildren()
  vi.clearAllMocks()
})

it('removes the chosen rows one by one after one confirmation', async () => {
  api.listItems.mockResolvedValueOnce([BOX_LIST])
  render(BOXES)
  await openRemoveOne()
  expect(api.listItems).toHaveBeenCalledWith(BOXES.path)
  expect(document.body.textContent).toContain('provider')
  expect(document.body.textContent).toContain('does not go to the Trash')
  expect(button('Remove 0 items')?.disabled).toBe(true)

  await click(checkbox('box libvirt 4.3.12 generic/debian12'))
  await click(checkbox('box virtualbox 1.2.0 ubuntu/jammy64'))
  expect(document.body.textContent).toContain(
    'vagrant box remove generic/debian12 --provider libvirt --box-version 4.3.12',
  )
  expect(document.body.textContent).toContain(
    'vagrant box remove ubuntu/jammy64 --provider virtualbox --box-version 1.2.0',
  )
  expect(api.removeItems).not.toHaveBeenCalled()

  await click(button('Remove 2 items'))
  expect(api.removeItems).toHaveBeenCalledOnce()
  expect(api.removeItems).toHaveBeenCalledWith(BOXES.path, 'box', [
    ['virtualbox', '1.2.0', 'ubuntu/jammy64'],
    ['libvirt', '4.3.12', 'generic/debian12'],
  ])
})

const MODEL_LIST: ItemList = {
  name: 'model',
  format: 'subfolders',
  fields: [],
  remove: null,
  rows: [
    { values: ['pub/m'], label: null, size: 2048 },
    { values: ['pub/n'], label: null, size: 4096 },
  ],
  error: null,
}

it('picks every row of a table with its checkbox', async () => {
  api.listItems.mockResolvedValueOnce([MODEL_LIST])
  render(MODELS)
  await openRemoveOne()
  const all = checkbox('All models')
  await click(all)
  expect(checkbox('model pub/m')?.getAttribute('aria-checked')).toBe('true')
  expect(checkbox('model pub/n')?.getAttribute('aria-checked')).toBe('true')
  expect(document.body.textContent).toContain('/home/u/.ollama/models/pub/n')

  await click(checkbox('model pub/n'))
  expect(all?.getAttribute('aria-checked')).toBe('mixed')
  await click(all)
  await click(button('Move 2 items to Trash'))
  expect(api.removeItems).toHaveBeenCalledWith(MODELS.path, 'model', [['pub/m'], ['pub/n']])
})

it('runs the remove all command of a table after its confirmation', async () => {
  api.listItems.mockResolvedValueOnce([
    {
      name: 'image',
      format: 'json',
      fields: ['id'],
      remove: '{engine} rmi <id>',
      rows: [{ values: ['abc'], label: null, size: null }],
      error: null,
    },
  ])
  render(
    cache({
      path: 'podman://podman',
      rule_name: 'Podman images',
      report_only: true,
      items: [
        {
          name: 'image',
          format: 'json',
          remove: '{engine} rmi <id>',
          remove_all: '{engine} image prune --all --force',
        },
      ],
    }),
  )
  await openRemoveOne()
  await click(button('Remove all images'))
  expect(document.body.textContent).toContain('{engine} image prune --all --force')
  expect(document.body.textContent).toContain('for good')
  expect(api.removeAllItems).not.toHaveBeenCalled()

  await click(button('Remove all'))
  expect(api.removeAllItems).toHaveBeenCalledWith('podman://podman', 'image')
  expect(api.removeItems).not.toHaveBeenCalled()
})

it('moves one subfolder to the Trash after the confirmation', async () => {
  api.listItems.mockResolvedValueOnce([
    {
      name: 'model',
      format: 'subfolders',
      fields: [],
      remove: null,
      rows: [{ values: ['pub/m'], label: null, size: 2048 }],
      error: null,
    },
  ])
  render(MODELS)
  await openRemoveOne()
  expect(document.body.textContent).toContain('goes to the Trash')
  expect(document.body.textContent).toContain('2.0 KiB')

  await click(checkbox('model pub/m'))
  expect(document.body.textContent).toContain('/home/u/.ollama/models/pub/m')
  expect(document.body.textContent).toContain('goes to the Trash')

  await click(button('Move 1 item to Trash'))
  expect(api.removeItems).toHaveBeenCalledWith(MODELS.path, 'model', [['pub/m']])
})

it('shows the error when the items cannot be listed', async () => {
  api.listItems.mockResolvedValueOnce([
    {
      name: 'image',
      format: 'json',
      fields: ['id'],
      remove: 'podman rmi <id>',
      rows: [],
      error: 'the list command `podman images` failed',
    },
    {
      name: 'volume',
      format: 'lines',
      fields: ['name'],
      remove: 'podman volume rm <name>',
      rows: [{ values: ['data'], label: null, size: null }],
      error: null,
    },
  ])
  render(BOXES)
  await openRemoveOne()
  expect(document.querySelector('[role="alert"]')?.textContent).toBe(
    'The items were not listed: the list command `podman images` failed',
  )
  expect(checkbox('volume data')).not.toBeNull()
  expect(button('Remove 0 items')?.disabled).toBe(true)
})

it('shows the error when the list call fails', async () => {
  api.listItems.mockRejectedValueOnce(new Error('the rule has no items table'))
  render(BOXES)
  await openRemoveOne()
  expect(document.querySelector('[role="alert"]')?.textContent).toBe(
    'The items were not listed: the rule has no items table',
  )
})
