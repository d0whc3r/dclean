// @vitest-environment happy-dom
import type { DuplicateFile, Duplicates } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'

import { DuplicateGroups } from './DuplicateGroups'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function file(path: string, ino: number): DuplicateFile {
  return { path, len: 10, dev: 1, ino, modified_secs: 0, reference: false }
}

const FOUND: Duplicates = {
  roots: ['/w'],
  references: [],
  groups: [
    { len: 10, hash: 'a', files: [file('/w/photos/a.jpg', 1), file('/w/photos/b.jpg', 2)] },
    { len: 10, hash: 'c', files: [file('/w/music/c.mp3', 3), file('/w/music/d.mp3', 4)] },
    { len: 30, hash: 'e', files: [file('/w/docs/e.pdf', 5), file('/w/mail/e.pdf', 6)] },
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

describe('DuplicateGroups', () => {
  let container: HTMLDivElement
  let root: Root

  function render(found: Duplicates) {
    const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity } } })
    client.setQueryData(['jobs'], [])
    act(() =>
      root.render(
        <QueryClientProvider client={client}>
          <DuplicateGroups key={found.groups.length} found={found} />
        </QueryClientProvider>,
      ),
    )
  }

  beforeEach(() => {
    container = document.createElement('div')
    document.body.append(container)
    root = createRoot(container)
    render(FOUND)
  })

  afterEach(() => {
    act(() => root.unmount())
    container.remove()
  })

  function search(text: string) {
    const input = container.querySelector('input[aria-label="Filter by path"]')
    if (!(input instanceof HTMLInputElement)) {
      throw new TypeError('no search')
    }
    // React tracks the value of a controlled input, so the test sets it as the browser does.
    act(() => {
      Reflect.apply(
        Reflect.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set ?? (() => {}),
        input,
        [text],
      )
      input.dispatchEvent(new Event('input', { bubbles: true }))
    })
  }

  const groups = () =>
    container.querySelectorAll('[aria-label="Duplicate groups"] section > ul > li').length
  const status = () =>
    container.querySelector('[role="group"][aria-label="Filters"] [role="status"]')?.textContent

  it('shows only the groups with a path that contains the search, without case', () => {
    expect(groups()).toBe(3)
    expect(status()).toBe('3 shown')

    search('PHOTOS')
    expect(groups()).toBe(1)
    expect(status()).toBe('1 shown')
    expect(container.textContent).toContain('a.jpg')
  })

  function pick(combobox: string, option: string) {
    click(container.querySelector(`[role="combobox"][aria-label="${combobox}"]`))
    click([...document.querySelectorAll('[role="option"]')].find((o) => o.textContent === option))
  }

  const headings = () => [...container.querySelectorAll('h3')].map((h) => h.textContent)
  const moveButton = () =>
    [...container.querySelectorAll('button')].find((b) => b.textContent === 'Move to Trash')

  it('groups by category under headings with the reclaimable bytes first', () => {
    expect(headings()).toEqual([])

    pick('Group by', 'Category')
    expect(headings()).toEqual(['30 B Documents, 1 group', '20 B Media, 2 groups'])
    expect(container.textContent).toContain('30 B to reclaim')
  })

  it('totals every matching group in a heading when only the first 200 show', () => {
    const many = Array.from({ length: 201 }, (_, i) => ({
      len: 10,
      hash: `m${i}`,
      files: [file(`/w/a/${i}.jpg`, 2 * i), file(`/w/b/${i}.jpg`, 2 * i + 1)],
    }))
    render({ ...FOUND, groups: many })
    pick('Group by', 'Category')
    expect(headings()).toEqual(['2.0 KiB Media, 201 groups'])
    expect(groups()).toBe(200)
    // It renders 200 groups: about 1 s on a Mac, and up to 8 s on the CI runner.
  }, 20_000)

  it('keeps the selection, the keep-one check, and Move to Trash in a grouped view', () => {
    pick('Group by', 'Folder')
    expect(container.querySelectorAll('[role="checkbox"]')).toHaveLength(6)
    click(container.querySelector('[aria-label="Select /w/docs/e.pdf"]'))
    expect(moveButton()?.disabled).toBe(false)

    click(container.querySelector('[aria-label="Select /w/mail/e.pdf"]'))
    expect(container.textContent).toContain('keep at least one copy of each group')
    expect(moveButton()?.disabled).toBe(true)
  })

  it('filters by category, and Clear filters shows every group again', () => {
    pick('Category', 'Documents')
    expect(groups()).toBe(1)
    expect(status()).toBe('1 shown')
    expect(container.textContent).toContain('e.pdf')

    click([...container.querySelectorAll('button')].find((b) => b.textContent === 'Clear filters'))
    expect(groups()).toBe(3)
  })

  it('says so when no group matches the search', () => {
    search('video')
    expect(groups()).toBe(0)
    expect(container.textContent).toContain('No duplicate group matches the filters.')
  })
})
