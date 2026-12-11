// @vitest-environment happy-dom
import type { FreeAfter } from '@dclean/api'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { describe, expect, it } from 'vitest'

import { FreeSpaceAfter } from './FreeSpaceAfter'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const FREE: FreeAfter = {
  volumes: [
    {
      mount: '/',
      free_bytes: 10 * 1024 ** 3,
      free_after: 12 * 1024 ** 3,
      removed: 1,
      trashed: 0,
      trashed_bytes: 0,
    },
    {
      mount: '/Volumes/Work',
      free_bytes: 1024 ** 3,
      free_after: 2 * 1024 ** 3,
      removed: 1,
      trashed: 0,
      trashed_bytes: 0,
    },
  ],
  left_out: ['/p/gone/node_modules'],
}

describe('FreeSpaceAfter', () => {
  it('shows the free space after the selection for each volume and names the items left out', () => {
    const host = document.createElement('div')
    document.body.append(host)
    const root = createRoot(host)
    act(() => {
      root.render(<FreeSpaceAfter free={FREE} />)
    })

    const lines = [
      ...(host.querySelector('[aria-label="Free space after the selection"]')?.children ?? []),
    ].map((line) => line.textContent)
    expect(lines).toEqual([
      '/: 10.0 GiB free now, 12.0 GiB after Delete permanently',
      'Work: 1.0 GiB free now, 2.0 GiB after Delete permanently',
      'Move to Trash keeps the bytes on the disk: it frees space when the Trash is emptied.',
      'Left out, volume unknown: /p/gone/node_modules',
    ])
    act(() => root.unmount())
    host.remove()
  })

  it('shows nothing for a selection without a volume', () => {
    const host = document.createElement('div')
    const root = createRoot(host)
    act(() => {
      root.render(<FreeSpaceAfter free={{ volumes: [], left_out: [] }} />)
    })
    expect(host.textContent).toBe('')
    act(() => root.unmount())
  })
})
