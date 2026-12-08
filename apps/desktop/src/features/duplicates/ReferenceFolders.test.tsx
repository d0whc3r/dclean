// @vitest-environment happy-dom
import type { DuplicateFile, Duplicates, Job } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, type ReactNode } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { DuplicateGroups } from './DuplicateGroups'
import { FindForm, type FindRequest } from './FindForm'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function file(path: string, ino: number, reference = false): DuplicateFile {
  return { path, len: 10, dev: 1, ino, modified_secs: 0, reference }
}

const ONLY_REFERENCES = {
  len: 10,
  hash: 'e',
  files: [file('/r/e.pdf', 5, true), file('/r/f.pdf', 6, true)],
}

const FOUND: Duplicates = {
  roots: ['/w'],
  references: ['/r'],
  groups: [
    {
      len: 10,
      hash: 'a',
      files: [file('/r/a.jpg', 1, true), file('/w/old/a.jpg', 2), file('/w/photos/a.jpg', 3)],
    },
    { len: 10, hash: 'c', files: [file('/w/music/c.mp3', 7), file('/w/music/d.mp3', 8)] },
    ONLY_REFERENCES,
  ],
  hard_links: [],
  unreadable: [],
  errors: 0,
  changed: 0,
}

function click(element: Element | null | undefined) {
  if (!(element instanceof HTMLElement)) {
    throw new TypeError('nothing to click')
  }
  act(() => element.click())
}

/** Sets the value of a controlled input as the browser does. */
function type(input: Element | null, text: string) {
  if (!(input instanceof HTMLInputElement)) {
    throw new TypeError('no input')
  }
  act(() => {
    Reflect.apply(
      Reflect.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set ?? (() => {}),
      input,
      [text],
    )
    input.dispatchEvent(new Event('input', { bubbles: true }))
  })
}

function button(text: string) {
  return [...document.querySelectorAll('button')].find((b) => b.textContent === text)
}

/** Base UI marks a disabled checkbox with `data-disabled`. */
function disabled(element: Element | null | undefined): boolean {
  return element instanceof HTMLElement && element.dataset.disabled !== undefined
}

describe('reference folders', () => {
  let container: HTMLDivElement
  let root: Root

  function render(node: ReactNode, jobs: Job[] = []) {
    const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity } } })
    client.setQueryData(['jobs'], jobs)
    act(() => root.render(<QueryClientProvider client={client}>{node}</QueryClientProvider>))
  }

  beforeEach(() => {
    container = document.createElement('div')
    document.body.append(container)
    root = createRoot(container)
  })

  afterEach(() => {
    act(() => root.unmount())
    container.remove()
  })

  const checkbox = (path: string) => container.querySelector(`[aria-label="Select ${path}"]`)
  const checked = () =>
    [...container.querySelectorAll('[role="checkbox"][aria-checked="true"]')].map((c) =>
      c.getAttribute('aria-label'),
    )

  it('sends the added reference folders with the search, and a removed one no more', () => {
    const onFind = vi.fn<(request: FindRequest) => void>()
    const idle = { paused: null, onResume() {}, onPause() {}, onCancel() {}, stopping: false }
    render(<FindForm root="/w" pending={false} onFind={onFind} controls={idle} />)
    const input = container.querySelector('#duplicates-reference')
    type(input, '/r')
    click(button('Add reference'))
    type(input, '/s')
    click(button('Add reference'))
    click(container.querySelector('[aria-label="Remove /s"]'))
    click(button('Find duplicates'))

    expect(container.querySelector('[aria-label="Reference folders"]')?.textContent).toContain('/r')
    expect(onFind).toHaveBeenCalledWith({ root: '/w', references: ['/r'], minSize: 1024 * 1024 })
  })

  it('labels each reference copy in a grouped view, and its checkbox stays disabled', () => {
    render(<DuplicateGroups found={FOUND} />)
    click(container.querySelector('[role="combobox"][aria-label="Group by"]'))
    click([...document.querySelectorAll('[role="option"]')].find((o) => o.textContent === 'Folder'))

    const labels = [...container.querySelectorAll('li li')]
      .filter((row) => row.textContent?.includes('Reference'))
      .map((row) => row.querySelector('[role="checkbox"]'))
    expect(labels).toHaveLength(3)
    for (const box of labels) {
      expect(disabled(box)).toBe(true)
    }
    expect(disabled(checkbox('/w/old/a.jpg'))).toBe(false)
  })

  it('selects only the copies of groups with a reference, for review before Move to Trash', () => {
    render(<DuplicateGroups found={FOUND} />)
    click(button('Select copies with a reference'))

    expect(checked()).toEqual(['Select /w/old/a.jpg', 'Select /w/photos/a.jpg'])
    expect(container.textContent).toContain('2 selected')
    click(checkbox('/w/old/a.jpg'))
    expect(checked()).toEqual(['Select /w/photos/a.jpg'])

    click(button('Move to Trash'))
    expect(document.body.textContent).toContain('Move the selected copies to the Trash?')
  })

  it('leaves a copy with a job out of the reference selection', () => {
    const job: Job = {
      id: 1,
      path: '/w/old/a.jpg',
      action: 'duplicate',
      state: 'failed',
      freed_bytes: 0,
      error: 'changed',
      output: [],
    }
    render(<DuplicateGroups found={FOUND} />, [job])
    click(button('Select copies with a reference'))

    expect(checked()).toEqual(['Select /w/photos/a.jpg'])
  })

  it('offers nothing in a group with only reference copies', () => {
    render(<DuplicateGroups found={{ ...FOUND, groups: [ONLY_REFERENCES] }} />)

    expect(button('Select copies with a reference')?.disabled).toBe(true)
    expect(disabled(checkbox('/r/e.pdf'))).toBe(true)
    expect(disabled(checkbox('/r/f.pdf'))).toBe(true)
  })
})
