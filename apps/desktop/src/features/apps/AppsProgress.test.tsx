// @vitest-environment happy-dom
import type { AppSize, InstalledApp } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { Apps } from './Apps'

const listeners = new Map<string, (data: unknown) => void>()
const { startApps } = vi.hoisted(() => ({ startApps: vi.fn(() => Promise.resolve(null)) }))

vi.mock('@dclean/api', () => ({
  api: {
    startApps,
    planUninstall: () => new Promise(() => {}),
    onAppsEvent: (type: string, callback: (data: unknown) => void) => {
      listeners.set(type, callback)
      return () => listeners.delete(type)
    },
  },
}))
let search: { path?: string } = {}
vi.mock('@tanstack/react-router', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  useSearch: () => search,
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

function size(name: string): AppSize {
  return { path: `/Applications/${name}.app`, app_bytes: 1024, leftover_bytes: 0, partial: null }
}

/** Runs `change`, and waits for the query cache, which notifies on the next task. */
async function settle(change: () => void) {
  await act(async () => {
    change()
    await new Promise<void>((resolve) => {
      setTimeout(resolve, 0)
    })
  })
}

async function send(type: string, data: unknown) {
  await settle(() => {
    listeners.get(type)?.(data)
  })
}

async function render() {
  const host = document.createElement('div')
  document.body.append(host)
  await settle(() => {
    createRoot(host).render(
      <QueryClientProvider client={new QueryClient()}>
        <Apps />
      </QueryClientProvider>,
    )
  })
}

const text = () => document.body.textContent ?? ''
const plan = () => document.querySelector('[role="region"][aria-label="Uninstall plan"]')

afterEach(() => {
  document.body.innerHTML = ''
  listeners.clear()
  search = {}
  vi.clearAllMocks()
  vi.useRealTimers()
})

describe('AppsProgress', () => {
  it('shows what is read, the apps done of the total, and the time, while the table grows', async () => {
    vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'] })
    await render()
    expect(startApps).toHaveBeenCalledOnce()
    expect(text()).toContain('Reading the installed apps')

    await send('apps_started', ['/Applications'])
    expect(text()).toContain('Reading /Applications')
    expect(text()).toMatch(/0 of 0 apps, 0 s/u)
    expect(text()).toMatch(/0 apps,/u)

    await send('apps_found', { apps: [app('Editor'), app('Mail')], sizes: [] })
    expect(text()).toMatch(/2 apps,/u)
    expect(text()).toMatch(/0 of 2 apps/u)

    await send('apps_progress', { done: 1, total: 2, current: 'Editor', size: size('Editor') })
    await settle(() => {
      vi.advanceTimersByTime(3000)
    })
    expect(text()).toContain('Measured Editor')
    expect(text()).toMatch(/1 of 2 apps, 3 s/u)
    expect(document.querySelector('progress')?.value).toBe(1)
  })

  it('keeps an open plan while a new read starts, and starts one read per visit', async () => {
    search = { path: '/Applications/Editor.app' }
    await render()
    await send('apps_started', ['/Applications'])
    await send('apps_found', { apps: [app('Editor')], sizes: [size('Editor')] })
    await send('apps_ended', { apps: 1, partial: 0, unreadable: [], duration_ms: 1 })
    const opened = plan()
    expect(opened).not.toBeNull()

    await send('apps_started', ['/Applications'])

    expect(plan()).toBe(opened)
    expect(startApps).toHaveBeenCalledOnce()
  })
})
