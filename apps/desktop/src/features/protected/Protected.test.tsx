// @vitest-environment happy-dom
import type { Exclusion, ExclusionChange, ExclusionList, HistoryEntry } from '@dclean/api'
import { Toaster } from '@dclean/ui/components/sonner'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
} from '@tanstack/react-router'
import { act, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { History } from '@/features/history/History'
import { Route } from '@/routes/protected'

import { Protected } from './Protected'

const api = vi.hoisted(() => ({
  listExclusions: vi.fn<() => Promise<ExclusionList>>(),
  editExclusion:
    vi.fn<
      (from: Exclusion | null, to: Exclusion | null, epoch: number) => Promise<ExclusionChange>
    >(),
  undoExclusions: vi.fn<(change: ExclusionChange) => Promise<null>>(),
  history: vi.fn<() => Promise<HistoryEntry[]>>(),
  getConfig: vi.fn(),
}))
vi.mock('@dclean/api', () => ({ api }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const LIST: ExclusionList = {
  epoch: 3,
  entries: [
    { path: '/w', kind: 'protect', recursive: true, state: 'present', covered_by: null },
    {
      path: '/Volumes/Ext/p',
      kind: 'protect',
      recursive: true,
      state: 'unmounted',
      covered_by: null,
    },
    {
      path: '/w/app/node_modules',
      kind: 'ignore',
      recursive: false,
      state: 'present',
      covered_by: '/w',
    },
    { path: '/gone/target', kind: 'ignore', recursive: false, state: 'missing', covered_by: null },
  ],
}

async function settle() {
  for (let i = 0; i < 10; i++) {
    // oxlint-disable-next-line no-await-in-loop
    await act(async () => {
      await new Promise<void>((resolve) => {
        setTimeout(resolve, 0)
      })
    })
  }
}

async function render(node: ReactNode) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const invalidate = vi.spyOn(client, 'invalidateQueries')
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  act(() => {
    root.render(
      <QueryClientProvider client={client}>
        {node}
        <Toaster />
      </QueryClientProvider>,
    )
  })
  await settle()
  return { invalidate, unmount: () => act(() => root.unmount()) }
}

const text = () => document.body.textContent ?? ''

/** The paths in the rows of the table. */
function rows(): string[] {
  return [...document.querySelectorAll('tbody tr')].map(
    (row) => row.querySelector('td')?.textContent ?? '',
  )
}

function button(name: string, scope: ParentNode = document): HTMLButtonElement {
  const found = [...scope.querySelectorAll('button')].find(
    (b) => b.textContent === name || b.getAttribute('aria-label') === name,
  )
  if (found === undefined) {
    throw new TypeError(`no button ${name}`)
  }
  return found
}

function rowOf(path: string): HTMLElement {
  const row = [...document.querySelectorAll<HTMLElement>('tbody tr')].find(
    (r) => r.querySelector('td')?.textContent?.startsWith(path) === true,
  )
  if (row === undefined) {
    throw new TypeError(`no row ${path}`)
  }
  return row
}

async function press(target: HTMLButtonElement) {
  act(() => target.click())
  await settle()
}

function type(field: HTMLInputElement, value: string) {
  act(() => {
    // React tracks the value through the native setter.
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(field, value)
    field.dispatchEvent(new Event('input', { bubbles: true }))
  })
}

function input(label: string): HTMLInputElement {
  const found = document.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)
  if (found === null) {
    throw new TypeError(`no input ${label}`)
  }
  return found
}

/** The confirm dialog: its text, then a press of its action. */
async function confirm(action: string): Promise<string> {
  const dialog = document.querySelector<HTMLElement>('[role="alertdialog"]')
  if (dialog === null) {
    throw new TypeError('no confirm dialog')
  }
  const said = dialog.textContent ?? ''
  await press(button(action, dialog))
  return said
}

function undoButton(): HTMLButtonElement | null {
  return document.querySelector<HTMLButtonElement>('[data-sonner-toast] button[data-action]')
}

function undo(): HTMLButtonElement {
  const found = undoButton()
  if (found === null) {
    throw new TypeError('no Undo in a toast')
  }
  return found
}

afterEach(() => {
  vi.resetAllMocks()
  document.body.innerHTML = ''
})

describe('Protected paths view', () => {
  it('is a section of the app, so desktop and web reach it', () => {
    expect(Route.options.staticData?.section).toMatchObject({ id: 'protected', label: 'Protected' })
  })

  it('lists each entry with kind, scope, state, and a covering ancestor, and filters them', async () => {
    api.listExclusions.mockResolvedValue(LIST)
    const view = await render(<Protected />)

    expect(rows()).toHaveLength(4)
    const child = rowOf('/w/app/node_modules').textContent
    expect(child).toContain('Ignored')
    expect(child).toContain('This folder only')
    expect(child).toContain('Also covered by the protected folder /w')
    expect(rowOf('/w').textContent).toContain('The folder and everything in it')
    expect(rowOf('/Volumes/Ext/p').textContent).toContain('Volume not mounted')
    expect(rowOf('/gone/target').textContent).toContain('Missing')

    type(input('Filter by path'), 'gone')
    expect(rows()).toEqual([expect.stringContaining('/gone/target')])
    type(input('Filter by path'), '')

    await press(button('Ignored'))
    expect(rows()).toHaveLength(2)
    await press(button('Missing'))
    expect(rows()).toEqual([expect.stringContaining('/gone/target')])
    await press(button('Clear filters'))
    await press(button('Not mounted'))
    expect(rows()).toEqual([expect.stringContaining('/Volumes/Ext/p')])
    view.unmount()
  })
})

describe('Changes in the Protected paths view', () => {
  it('adds a path after the confirm step, offers Undo, and refreshes the list and the cleanup state', async () => {
    const change: ExclusionChange = { kind: 'ignore', added: ['/new'], epoch: 4 }
    api.listExclusions.mockResolvedValue(LIST)
    api.editExclusion.mockResolvedValue(change)
    api.undoExclusions.mockResolvedValue(null)
    const view = await render(<Protected />)

    type(input('Path'), '/new')
    await press(button('Ignore'))
    await press(button('Add'))
    expect(api.editExclusion).not.toHaveBeenCalled()
    expect(await confirm('Save')).toContain('Ignore /new?')
    expect(api.editExclusion).toHaveBeenCalledWith(null, { path: '/new', kind: 'ignore' }, 3)
    expect(view.invalidate).toHaveBeenCalled()
    expect(api.listExclusions).toHaveBeenCalledTimes(2)

    view.invalidate.mockClear()
    await press(undo())
    expect(api.undoExclusions).toHaveBeenCalledWith(change)
    expect(text()).toContain('Undone')
    expect(view.invalidate).toHaveBeenCalled()
    view.unmount()
  })

  it('edits a path as one replacement after the confirm step', async () => {
    api.listExclusions.mockResolvedValue(LIST)
    api.editExclusion.mockResolvedValue({ kind: 'protect', added: ['/work'], epoch: 4 })
    const view = await render(<Protected />)

    await press(button('Edit', rowOf('/w')))
    expect(button('Save edit').disabled).toBe(true)
    type(input('Path'), '/work')
    expect(button('Save edit').disabled).toBe(false)
    await press(button('Save edit'))
    expect(await confirm('Save')).toContain('Replace /w with /work?')
    expect(api.editExclusion).toHaveBeenCalledWith(
      { path: '/w', kind: 'protect' },
      { path: '/work', kind: 'protect' },
      3,
    )
    expect(undoButton()).toBeInstanceOf(HTMLButtonElement)
    view.unmount()
  })

  it('swaps protected and ignored after the confirm step', async () => {
    api.listExclusions.mockResolvedValue(LIST)
    api.editExclusion.mockResolvedValue({ kind: 'ignore', added: ['/w'], epoch: 4 })
    const view = await render(<Protected />)

    await press(button('Make ignored', rowOf('/w')))
    expect(await confirm('Save')).toContain('Make /w ignored?')
    expect(api.editExclusion).toHaveBeenCalledWith(
      { path: '/w', kind: 'protect' },
      { path: '/w', kind: 'ignore' },
      3,
    )
    view.unmount()
  })

  it('says that a removal makes items eligible again without a cleanup, and Cancel changes nothing', async () => {
    api.listExclusions.mockResolvedValue(LIST)
    api.editExclusion.mockResolvedValue({ kind: 'protect', added: [], epoch: 4 })
    const view = await render(<Protected />)

    await press(button('Remove /w'))
    expect(await confirm('Cancel')).toContain(
      'Matching items become eligible again at the next scan. dclean starts no cleanup.',
    )
    expect(api.editExclusion).not.toHaveBeenCalled()

    await press(button('Remove /w'))
    await confirm('Remove')
    expect(api.editExclusion).toHaveBeenCalledWith({ path: '/w', kind: 'protect' }, null, 3)
    expect(text()).toContain('Removed.')
    expect(undoButton()).toBeInstanceOf(HTMLButtonElement)
    view.unmount()
  })

  it('shows why a refused change saved nothing', async () => {
    api.listExclusions.mockResolvedValue(LIST)
    api.editExclusion.mockRejectedValue(new Error('/w/x is inside the protected folder /w'))
    const view = await render(<Protected />)

    type(input('Path'), '/w/x')
    await press(button('Add'))
    await confirm('Save')
    expect(document.querySelector('[role="alert"]')?.textContent).toBe(
      'Nothing changed: /w/x is inside the protected folder /w',
    )
    const toasts = [...document.querySelectorAll('[data-sonner-toast]')].map((t) => t.textContent)
    expect(toasts.join()).not.toContain('/w/x')
    view.unmount()
  })
})

describe('A removed path', () => {
  it('keeps a removed path in its place, disabled, until a filter changes', async () => {
    api.listExclusions.mockResolvedValue(LIST)
    api.editExclusion.mockResolvedValue({ kind: 'protect', added: [], epoch: 4 })
    const view = await render(<Protected />)
    const place = rows().findIndex((path) => path.startsWith('/Volumes/Ext/p'))

    api.listExclusions.mockResolvedValue({ epoch: 4, entries: LIST.entries.slice(1) })
    await press(button('Remove /w'))
    await confirm('Remove')

    const gone = rowOf('/w')
    expect(gone.getAttribute('aria-disabled')).toBe('true')
    expect(gone.textContent).toContain('Removed')
    expect(button('Remove /w').closest('[inert]')).not.toBeNull()
    expect(rows().findIndex((path) => path.startsWith('/Volumes/Ext/p'))).toBe(place)
    expect(rowOf('/Volumes/Ext/p').getAttribute('aria-disabled')).toBeNull()

    type(input('Filter by path'), '/')
    expect(rows()).toHaveLength(3)
    view.unmount()
  })
})

describe('History', () => {
  it('no longer lists the protected and ignored paths', async () => {
    api.history.mockResolvedValue([])
    const rootRoute = createRootRoute()
    const routeTree = rootRoute.addChildren([
      createRoute({
        getParentRoute: () => rootRoute,
        path: '/history',
        component: History,
      }),
    ])
    const router = createRouter({
      routeTree,
      history: createMemoryHistory({ initialEntries: ['/history'] }),
    })
    const view = await render(<RouterProvider router={router} />)
    await act(async () => {
      await router.load()
    })
    await settle()

    expect(text()).toContain('History')
    expect(text()).not.toContain('Ignored and protected')
    expect(api.getConfig).not.toHaveBeenCalled()
    view.unmount()
  })
})
