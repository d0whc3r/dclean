// @vitest-environment happy-dom
import type { AppSize, InstalledApp, PartialReason } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { Apps } from './Apps'

const listeners = new Map<string, (data: unknown) => void>()

vi.mock('@dclean/api', () => ({
  api: {
    startApps: () => Promise.resolve(null),
    onAppsEvent: (type: string, callback: (data: unknown) => void) => {
      listeners.set(type, callback)
      return () => listeners.delete(type)
    },
  },
}))
vi.mock('@tanstack/react-router', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  useSearch: () => ({}),
  useNavigate: () => vi.fn(),
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function app(name: string): InstalledApp {
  return {
    id: `com.example.${name}`,
    name,
    version: null,
    path: `/Applications/${name}.app`,
    source: 'bundle',
    package: null,
    scope: 'user',
  }
}

const CACHES: PartialReason = { path: '/u/Library/Caches', reason: 'denied', more: 0 }

function size(name: string, partial: PartialReason | null = null): AppSize {
  return { path: `/Applications/${name}.app`, app_bytes: 1024, leftover_bytes: 0, partial }
}

async function send(type: string, data: unknown) {
  await act(async () => {
    listeners.get(type)?.(data)
    await new Promise<void>((resolve) => {
      setTimeout(resolve, 0)
    })
  })
}

async function render() {
  const host = document.createElement('div')
  document.body.append(host)
  await act(async () => {
    createRoot(host).render(
      <QueryClientProvider client={new QueryClient()}>
        <Apps />
      </QueryClientProvider>,
    )
    await new Promise<void>((resolve) => {
      setTimeout(resolve, 0)
    })
  })
}

/** Reads Editor, Mail, and Notes; the Caches folder makes Mail and Notes incomplete. */
async function readWithIncompleteSizes() {
  await render()
  await send('apps_started', ['/Applications'])
  await send('apps_found', {
    apps: [app('Editor'), app('Mail'), app('Notes')],
    sizes: [size('Editor'), size('Mail', CACHES), size('Notes', CACHES)],
  })
}

const text = () => document.body.textContent ?? ''
const notes = () => [...document.querySelectorAll('[role="status"]')].map((s) => s.textContent)

afterEach(() => {
  document.body.innerHTML = ''
  listeners.clear()
})

describe('incomplete sizes on the Apps page', () => {
  it('shows no page-level block, only one quiet line after the read', async () => {
    await readWithIncompleteSizes()
    expect(text()).not.toContain('incomplete')

    await send('apps_ended', {
      apps: 3,
      partial: 2,
      unreadable: [{ path: CACHES.path, reason: 'denied', apps: 2 }],
      duration_ms: 40,
    })

    const lines = notes().filter((line) => line?.includes('incomplete'))
    expect(lines).toHaveLength(1)
    expect(lines[0]).toContain('2 sizes are incomplete')
    expect(document.querySelectorAll('li')).toHaveLength(0)
    expect(text()).not.toContain('Mail: cannot read')
  })

  it('names a folder that affects many apps once, with the count of apps', async () => {
    await readWithIncompleteSizes()
    await send('apps_ended', {
      apps: 3,
      partial: 2,
      unreadable: [{ path: CACHES.path, reason: 'denied', apps: 2 }],
      duration_ms: 40,
    })

    expect(text()).toContain('/u/Library/Caches cannot be read (permission denied) for 2 apps')
    expect(text().split('/u/Library/Caches cannot be read')).toHaveLength(2)
  })

  it('uses no warning color or icon', async () => {
    await readWithIncompleteSizes()
    await send('apps_ended', { apps: 3, partial: 2, unreadable: [], duration_ms: 40 })

    const line = document.querySelector('[role="status"]:has(button)')
    expect(line?.textContent).toContain('incomplete')
    expect(line?.querySelector('svg')).toBeNull()
    expect(line?.innerHTML).not.toMatch(/text-(primary|destructive|warning)/u)
  })

  it('filters the table to the apps whose size is incomplete', async () => {
    await readWithIncompleteSizes()
    await send('apps_ended', { apps: 3, partial: 2, unreadable: [], duration_ms: 40 })
    expect(text()).toMatch(/3 apps,/u)

    const show = [...document.querySelectorAll('button')].find(
      (b) => b.textContent === 'Show only these',
    )
    await act(async () => {
      show?.click()
      await Promise.resolve()
    })

    expect(text()).toMatch(/2 apps,/u)
    const clear = document.querySelector<HTMLButtonElement>('[aria-label="Clear Incomplete size"]')
    expect(clear).not.toBeNull()
    await act(async () => {
      clear?.click()
      await Promise.resolve()
    })
    expect(text()).toMatch(/3 apps,/u)
  })

  it('says nothing when every size is complete', async () => {
    await render()
    await send('apps_started', ['/Applications'])
    await send('apps_found', { apps: [app('Editor')], sizes: [size('Editor')] })
    await send('apps_ended', { apps: 1, partial: 0, unreadable: [], duration_ms: 1 })

    expect(text()).not.toContain('incomplete')
  })
})
