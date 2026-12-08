// @vitest-environment happy-dom
import type { InstalledApp, OrphanReport, Source } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { Apps } from './Apps'

const listeners = new Map<string, (data: unknown) => void>()
const { orphanLeftovers, revealPath } = vi.hoisted(() => ({
  orphanLeftovers: vi.fn<() => Promise<OrphanReport>>(),
  revealPath: vi.fn(() => Promise.resolve(null)),
}))

vi.mock('@dclean/api', () => ({
  api: {
    startApps: () => Promise.resolve(null),
    orphanLeftovers,
    revealPath,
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

function app(source: Source): InstalledApp {
  return {
    id: 'com.example.Kept',
    name: 'Kept',
    version: null,
    path: '/Applications/Kept.app',
    source,
    package: null,
    scope: 'user',
  }
}

const CACHE = '/Users/me/Library/Caches/com.gone.Editor'

async function settle(change: () => void) {
  await act(async () => {
    change()
    await new Promise<void>((resolve) => {
      setTimeout(resolve, 0)
    })
  })
}

async function render(source: Source) {
  const host = document.createElement('div')
  document.body.append(host)
  await settle(() => {
    createRoot(host).render(
      <QueryClientProvider client={new QueryClient()}>
        <Apps />
      </QueryClientProvider>,
    )
  })
  await settle(() => listeners.get('apps_started')?.(['/Applications']))
  await settle(() => listeners.get('apps_found')?.({ apps: [app(source)], sizes: [] }))
}

const section = () => document.querySelector('section[aria-labelledby="orphans-h"]')
const button = (name: string) =>
  [...(section()?.querySelectorAll('button') ?? [])].find((b) => b.textContent === name)

afterEach(() => {
  document.body.innerHTML = ''
  listeners.clear()
  vi.clearAllMocks()
})

describe('OrphanLeftovers', () => {
  it('runs the report on demand and shows evidence, size, and confidence with only a Reveal action', async () => {
    orphanLeftovers.mockResolvedValue({
      supported: true,
      items: [
        { path: CACHE, location: 'Caches', id: 'com.gone.Editor', size: 2048, confidence: 'high' },
        {
          path: '/L/Caches/org.short',
          location: 'Caches',
          id: 'org.short',
          size: 0,
          confidence: 'low',
        },
      ],
      incomplete: [],
    })
    await render('bundle')
    expect(orphanLeftovers).not.toHaveBeenCalled()

    await settle(() => button('Find leftovers')?.click())

    const rows = section()?.querySelectorAll('tbody tr') ?? []
    expect(rows).toHaveLength(2)
    expect(rows[0]?.textContent).toContain('Caches')
    expect(rows[0]?.textContent).toContain('com.gone.Editor')
    expect(rows[0]?.textContent).toContain('2.0 KiB')
    expect(rows[0]?.textContent).toContain('High')
    expect(rows[1]?.textContent).toContain('Low')
    expect(section()?.querySelector('input')).toBeNull()
    expect(section()?.textContent).not.toMatch(/Trash|Delete|Remove/u)
    const actions = [...(rows[0]?.querySelectorAll('button') ?? [])].map((b) => b.textContent)
    expect(actions).toEqual(['Show in folder'])

    await settle(() => rows[0]?.querySelector('button')?.click())
    expect(revealPath).toHaveBeenCalledWith(CACHE)
  })

  it('says why the report is incomplete and claims no absence', async () => {
    orphanLeftovers.mockResolvedValue({
      supported: true,
      items: [],
      incomplete: ['cannot read the app folder /Applications: denied'],
    })
    await render('bundle')

    await settle(() => button('Find leftovers')?.click())

    expect(section()?.textContent).toContain('cannot read the app folder /Applications: denied')
    expect(section()?.textContent).toContain('cannot tell which apps are installed')
    expect(section()?.textContent).not.toContain('No cache folder of a removed app')
  })

  it('is not shown on Linux', async () => {
    await render('desktop')

    expect(document.body.textContent).toMatch(/1 apps?,/u)
    expect(section()).toBeNull()
  })
})
