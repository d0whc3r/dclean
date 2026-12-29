// @vitest-environment happy-dom
import type { ScanRoot } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'

import { ScopeDialog } from './ScopeDialog'

// The saved roots of the fake config.toml.
const saved = vi.hoisted(() => ({ roots: [] as ScanRoot[], refuse: null as string | null }))
vi.mock('@dclean/api', () => ({
  hasFolderDialog: () => false,
  api: {
    scanRoots: () => Promise.resolve(saved.roots),
    addScanRoot: (path: string) => {
      if (saved.refuse !== null) {
        return Promise.reject(new Error(saved.refuse))
      }
      saved.roots = [...saved.roots, { path, exists: true }]
      return Promise.resolve(saved.roots)
    },
    removeScanRoot: (path: string) => {
      saved.roots = saved.roots.filter((r) => r.path !== path)
      return Promise.resolve(saved.roots)
    },
    setDefaultScanRoot: (path: string) => {
      if (saved.refuse !== null) {
        return Promise.reject(new Error(saved.refuse))
      }
      const existing = saved.roots.find((r) => r.path === path)
      const rest = saved.roots.filter((r) => r.path !== path)
      saved.roots = [existing ?? { path, exists: true }, ...rest]
      return Promise.resolve(saved.roots)
    },
  },
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let mounted: Root | null = null

afterEach(() => {
  saved.refuse = null
  act(() => mounted?.unmount())
  document.body.innerHTML = ''
})

/** Waits inside `act` until `check` passes: a fixed sleep loses the race on a busy machine. */
async function until(check: () => void) {
  await act(() => vi.waitFor(check))
}

function button(name: string): HTMLButtonElement {
  const found = [...document.querySelectorAll<HTMLButtonElement>('button')].find(
    (b) => (b.textContent ?? '').includes(name) || b.getAttribute('aria-label') === name,
  )
  if (found === undefined) {
    throw new Error(`no button ${name}`)
  }
  return found
}

// The defaults of main.tsx: a cached list stays fresh until something reads it again.
const client = new QueryClient({
  defaultOptions: {
    queries: { staleTime: Number.POSITIVE_INFINITY, refetchOnWindowFocus: false, retry: 1 },
  },
})

async function open(onScan: (root: string | null) => void) {
  const host = document.createElement('div')
  document.body.append(host)
  mounted = createRoot(host)
  act(() => {
    mounted?.render(
      <QueryClientProvider client={client}>
        <ScopeDialog root="/w/now" onScan={onScan} />
      </QueryClientProvider>,
    )
  })
  act(() => button('/w/now').click())
  await until(() => {
    const text = document.body.textContent
    expect(text.includes('No saved folders.') || document.querySelector('li button') !== null).toBe(
      true,
    )
  })
}

function type(value: string) {
  const input = document.querySelector<HTMLInputElement>('#scan-root')
  if (input === null) {
    throw new Error('no folder field')
  }
  act(() => {
    // React tracks the value through the native setter.
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(input, value)
    input.dispatchEvent(new Event('input', { bubbles: true }))
  })
}

it('lists the saved roots, marks a missing one, and scans the one the user chooses', async () => {
  saved.roots = [
    { path: '~/work', exists: true },
    { path: '/Volumes/Gone', exists: false },
  ]
  const onScan = vi.fn<(root: string | null) => void>()
  await open(onScan)

  const gone = button('/Volumes/Gone')
  expect(gone.disabled).toBe(true)
  expect(gone.parentElement?.textContent).toContain('not found')
  expect(document.body.textContent).toContain('default')

  act(() => button('~/work').click())
  expect(onScan).toHaveBeenCalledWith('~/work')
})

it('saves the typed folder and removes a missing root', async () => {
  saved.roots = [{ path: '/Volumes/Gone', exists: false }]
  await open(vi.fn<(root: string | null) => void>())

  type('/w/new')
  act(() => button('Save this folder').click())
  await until(() => {
    expect(saved.roots.map((r) => r.path)).toEqual(['/Volumes/Gone', '/w/new'])
    expect(button('/w/new').disabled).toBe(false)
  })

  act(() => button('Remove /Volumes/Gone from the saved folders').click())
  await until(() => {
    expect(saved.roots.map((r) => r.path)).toEqual(['/w/new'])
    expect(document.body.textContent).not.toContain('/Volumes/Gone')
  })
})

it('still scans a typed path', async () => {
  saved.roots = []
  const onScan = vi.fn<(root: string | null) => void>()
  await open(onScan)
  // The list of the previous test can show before the empty list loads.
  await until(() => expect(document.body.textContent).toContain('No saved folders.'))

  type('/w/typed')
  act(() => button('Scan').click())
  expect(onScan).toHaveBeenCalledWith('/w/typed')
})

it('shows a refused save and keeps the list', async () => {
  saved.roots = [{ path: '/w/x', exists: true }]
  saved.refuse = '/w/x is already a saved root'
  await open(vi.fn<(root: string | null) => void>())

  type('/w/x/')
  act(() => button('Save this folder').click())
  await until(() =>
    expect(document.querySelector('[role="alert"]')?.textContent).toBe(
      '/w/x is already a saved root',
    ),
  )
  expect(saved.roots.map((r) => r.path)).toEqual(['/w/x'])
  expect(document.querySelectorAll('li button[aria-label^="Remove"]')).toHaveLength(1)
})

it('promotes a saved folder or sets a typed folder as default', async () => {
  saved.roots = [
    { path: '~/first', exists: true },
    { path: '~/second', exists: true },
  ]
  await open(vi.fn<(root: string | null) => void>())
  await until(() => expect(document.body.textContent).toContain('~/second'))

  act(() => button('Set ~/second as the default scan folder').click())
  await until(() => {
    expect(saved.roots.map((r) => r.path)).toEqual(['~/second', '~/first'])
  })

  type('/w/preferred')
  act(() => button('Set as default').click())
  await until(() => {
    expect(saved.roots.map((r) => r.path)).toEqual(['/w/preferred', '~/second', '~/first'])
  })
})

it('shows an error when setting an invalid folder as default', async () => {
  saved.roots = [{ path: '~/first', exists: true }]
  saved.refuse = 'bad: not a folder'
  await open(vi.fn<(root: string | null) => void>())

  type('bad')
  act(() => button('Set as default').click())
  await until(() =>
    expect(document.querySelector('[role="alert"]')?.textContent).toBe('bad: not a folder'),
  )
  expect(saved.roots.map((r) => r.path)).toEqual(['~/first'])
})
