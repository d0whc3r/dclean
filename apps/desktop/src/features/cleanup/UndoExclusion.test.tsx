// @vitest-environment happy-dom
import type { ExcludeKind, ExclusionChange } from '@dclean/api'
import { Toaster } from '@dclean/ui/components/sonner'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { useBulkExclude, useExclude } from './clean-actions'

const api = vi.hoisted(() => ({
  excludePaths: vi.fn<(paths: string[], kind: ExcludeKind) => Promise<ExclusionChange>>(),
  undoExclusions: vi.fn<(change: ExclusionChange) => Promise<null>>(),
}))
vi.mock('@dclean/api', () => ({ api }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function Harness({ paths }: { paths: string[] }) {
  const exclude = useExclude()
  const bulk = useBulkExclude()
  return (
    <>
      <button
        type="button"
        onClick={() => exclude.mutate({ path: paths[0] ?? '', kind: 'protect' })}
      >
        One
      </button>
      <button type="button" onClick={() => bulk.mutate({ paths, kind: 'protect' })}>
        Many
      </button>
      <Toaster />
    </>
  )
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

function render(paths: string[]) {
  const client = new QueryClient()
  const invalidate = vi.spyOn(client, 'invalidateQueries')
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  act(() => {
    root.render(
      <QueryClientProvider client={client}>
        <Harness paths={paths} />
      </QueryClientProvider>,
    )
  })
  return { invalidate, unmount: () => act(() => root.unmount()) }
}

function button(name: string): HTMLButtonElement | null {
  return [...document.querySelectorAll('button')].find((b) => b.textContent === name) ?? null
}

/** The Undo button of the toast that shows `message`. */
function undoButton(message: string): HTMLButtonElement | null {
  const shown = [...document.querySelectorAll('[data-sonner-toast]')].find((t) =>
    t.textContent.includes(message),
  )
  return shown?.querySelector<HTMLButtonElement>('button[data-action]') ?? null
}

async function press(target: HTMLButtonElement | null) {
  if (target === null) {
    throw new TypeError('the button is missing')
  }
  act(() => target.click())
  await settle()
}

const text = () => document.body.textContent ?? ''

afterEach(() => {
  vi.resetAllMocks()
  document.body.innerHTML = ''
})

describe('Undo after Protect or Ignore', () => {
  it('offers a keyboard-reachable Undo that removes the added path and refreshes the views', async () => {
    const change: ExclusionChange = { kind: 'protect', added: ['/p/web'], epoch: 4 }
    api.excludePaths.mockResolvedValue(change)
    api.undoExclusions.mockResolvedValue(null)
    const view = render(['/p/web'])

    await press(button('One'))
    const undo = undoButton('dclean keeps web out of every scan.')
    expect(undo).toBeInstanceOf(HTMLButtonElement)
    expect(undo?.getAttribute('tabindex')).toBeNull()
    undo?.focus()
    expect(document.activeElement).toBe(undo)
    view.invalidate.mockClear()

    await press(undo)
    expect(api.undoExclusions).toHaveBeenCalledWith(change)
    expect(text()).toContain('Undone: 1 project is no longer protected.')
    expect(text()).toContain('A rescan shows their candidates again.')
    expect(view.invalidate).toHaveBeenCalled()
    view.unmount()
  })

  it('shows the reason of a stale undo and still refreshes the views', async () => {
    api.excludePaths.mockResolvedValue({ kind: 'protect', added: ['/p/web'], epoch: 4 })
    api.undoExclusions.mockRejectedValue(
      new Error('the ignored and protected paths changed after this action'),
    )
    const view = render(['/p/web'])

    await press(button('One'))
    view.invalidate.mockClear()
    await press(undoButton('dclean keeps web out of every scan.'))
    expect(text()).toContain(
      'Undo did not run: the ignored and protected paths changed after this action',
    )
    expect(view.invalidate).toHaveBeenCalled()
    view.unmount()
  })

  it('names the paths of a partial batch and undoes only the added ones', async () => {
    const change: ExclusionChange = { kind: 'protect', added: ['/p/a', '/p/b'], epoch: 7 }
    api.excludePaths.mockResolvedValue(change)
    api.undoExclusions.mockResolvedValue(null)
    const view = render(['/p/a', '/p/b', '/p/pre', '/p/a'])

    await press(button('Many'))
    expect(api.excludePaths).toHaveBeenCalledWith(['/p/a', '/p/b', '/p/pre'], 'protect')
    const message = 'Protected 2 projects. 1 project was already protected.'
    expect(text()).toContain(message)
    await press(undoButton(message))
    expect(api.undoExclusions).toHaveBeenCalledWith(change)
    view.unmount()
  })

  it('says only that a batch was already listed when it added nothing', async () => {
    api.excludePaths.mockResolvedValue({ kind: 'protect', added: [], epoch: 2 })
    const view = render(['/p/a', '/p/b'])

    await press(button('Many'))
    const message = '2 projects were already protected.'
    expect(text()).toContain(message)
    expect(text()).not.toContain('Protected 0 projects.')
    expect(undoButton(message)).toBeNull()
    view.unmount()
  })

  it('offers no Undo when the path was already listed', async () => {
    api.excludePaths.mockResolvedValue({ kind: 'protect', added: [], epoch: 2 })
    const view = render(['/p/web'])

    await press(button('One'))
    expect(text()).toContain('web is already protected.')
    expect(undoButton('web is already protected.')).toBeNull()
    view.unmount()
  })
})
