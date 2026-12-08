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
  return { path, len: 10, dev: 1, ino }
}

const FOUND: Duplicates = {
  roots: ['/w'],
  groups: [
    { len: 10, hash: 'a', files: [file('/w/photos/a.jpg', 1), file('/w/photos/b.jpg', 2)] },
    { len: 10, hash: 'c', files: [file('/w/music/c.mp3', 3), file('/w/music/d.mp3', 4)] },
  ],
  hard_links: [],
  unreadable: [],
  errors: 0,
  changed: 0,
}

describe('DuplicateGroups', () => {
  let container: HTMLDivElement
  let root: Root

  beforeEach(() => {
    container = document.createElement('div')
    document.body.append(container)
    root = createRoot(container)
    const client = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity } } })
    client.setQueryData(['jobs'], [])
    act(() =>
      root.render(
        <QueryClientProvider client={client}>
          <DuplicateGroups found={FOUND} />
        </QueryClientProvider>,
      ),
    )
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
    container.querySelectorAll('[aria-label="Duplicate groups"] > ul > li').length
  const status = () => container.querySelector('[role="status"].sr-only')?.textContent

  it('shows only the groups with a path that contains the search, without case', () => {
    expect(groups()).toBe(2)
    expect(status()).toBe('2 shown')

    search('PHOTOS')
    expect(groups()).toBe(1)
    expect(status()).toBe('1 shown')
    expect(container.textContent).toContain('a.jpg')
  })

  it('says so when no group matches the search', () => {
    search('video')
    expect(groups()).toBe(0)
    expect(container.textContent).toContain('No duplicate group matches the search.')
  })
})
