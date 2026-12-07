// @vitest-environment happy-dom
import type { TrashStatus } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { EmptyTrash } from './EmptyTrash'

const startJobs = vi.hoisted(() => vi.fn(() => Promise.resolve([])))
vi.mock('@dclean/api', () => ({ api: { startJobs } }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function trash(patch: Partial<TrashStatus> = {}): TrashStatus {
  return { bytes: 3 * 1024 ** 2, items: 3, accessible: true, dirs: ['/home/u/.Trash'], ...patch }
}

function render(status: TrashStatus): HTMLElement {
  const host = document.createElement('div')
  document.body.append(host)
  act(() => {
    createRoot(host).render(
      <QueryClientProvider client={new QueryClient()}>
        <EmptyTrash trash={status} />
      </QueryClientProvider>,
    )
  })
  return host
}

function button(name: string, root: ParentNode = document): HTMLButtonElement {
  const found = [...root.querySelectorAll('button')].find((b) => b.textContent === name)
  if (found === undefined) {
    throw new Error(`no button ${name}: ${document.body.textContent}`)
  }
  return found
}

function click(name: string, root: ParentNode = document) {
  act(() => {
    button(name, root).click()
  })
}

afterEach(() => {
  document.body.innerHTML = ''
  startJobs.mockClear()
})

describe('EmptyTrash', () => {
  it('names the size and the item count, and Cancel starts nothing', () => {
    render(trash())
    click('Empty Trash')
    expect(document.body.textContent).toContain('Empty Trash (3.0 MiB, 3 items)?')
    click('Cancel')
    expect(startJobs).not.toHaveBeenCalled()
  })

  it('starts an empty-trash job when the user confirms', async () => {
    render(trash())
    click('Empty Trash')
    const dialog = document.querySelector('[role="alertdialog"]')
    expect(dialog).not.toBeNull()
    click('Empty Trash', dialog ?? document)
    await vi.waitFor(() => {
      expect(startJobs).toHaveBeenCalledWith([{ path: '', action: 'empty_trash' }])
    })
  })

  it('shows no button for an empty Trash and a note for an unreadable one', () => {
    const empty = render(trash({ items: 0, bytes: 0 }))
    expect(empty.querySelector('button')).toBeNull()
    const denied = render(trash({ accessible: false }))
    expect(denied.textContent).toContain('Full Disk Access')
  })
})
