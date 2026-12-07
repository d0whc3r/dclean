// @vitest-environment happy-dom
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { AppName, AppPath } from './AppCells'
import type { AppRow } from './filters'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const APP: AppRow = {
  id: 'com.apple.Maps',
  name: 'Maps',
  version: '3.0',
  path: '/System/Applications/Maps.app',
  source: 'bundle',
  package: null,
  scope: 'system',
  app_bytes: 1,
  leftover_bytes: 1,
  total: 2,
}

let container: HTMLDivElement

function render(node: React.ReactNode) {
  container = document.createElement('div')
  document.body.append(container)
  act(() => {
    createRoot(container).render(node)
  })
}

afterEach(() => container.remove())

describe('AppName', () => {
  it('shows the name over the version and the kind, and opens the plan', () => {
    const onOpen = vi.fn<(app: AppRow) => void>()
    render(<AppName app={APP} onOpen={onOpen} />)
    const lines = [...container.querySelectorAll('button > span')].map((s) => s.textContent)
    expect(lines).toEqual(['Maps', '3.0 · App bundle'])
    act(() => {
      container.querySelector('button')?.click()
    })
    expect(onOpen).toHaveBeenCalledWith(APP)
  })
})

describe('AppPath', () => {
  it('keeps the path on one line with the full path as its title', () => {
    render(<AppPath path={APP.path} />)
    const span = container.querySelector('span')
    expect(span?.className).toContain('truncate')
    expect(span?.title).toBe(APP.path)
  })
})
