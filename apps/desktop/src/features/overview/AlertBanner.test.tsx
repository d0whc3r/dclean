// @vitest-environment happy-dom
import type { Alert } from '@dclean/api'
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from '@tanstack/react-router'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it } from 'vitest'

import { AlertBanner } from './AlertBanner'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const MIB = 1024 ** 2

function alert(patch: Partial<Alert>): Alert {
  return {
    rule_id: 'rust-growth',
    scope: 'ecosystem',
    key: 'rust',
    baseline: 100 * MIB,
    current: 300 * MIB,
    change: 200 * MIB,
    percent: 200,
    growth_bytes: 50 * MIB,
    growth_percent: 25,
    command: 'dclean scan /home/u --ecosystem rust',
    ...patch,
  }
}

async function render(alerts?: Alert[]) {
  const router = createRouter({
    routeTree: createRootRoute({ component: () => <AlertBanner alerts={alerts} /> }),
    history: createMemoryHistory({ initialEntries: ['/'] }),
  })
  const container = document.createElement('div')
  document.body.append(container)
  await act(async () => {
    createRoot(container).render(<RouterProvider router={router} />)
    await router.load()
  })
  return container
}

afterEach(() => {
  document.body.replaceChildren()
})

describe('AlertBanner', () => {
  it('shows scope, baseline, current, and threshold, with a link to what grew', async () => {
    const view = await render([
      alert({}),
      alert({ rule_id: 'api', scope: 'project', key: '/home/u/api', growth_percent: null }),
      alert({ rule_id: 'all', scope: 'total', key: null, growth_bytes: null }),
    ])
    const status = view.querySelector('[role="status"]')
    const items = [...view.querySelectorAll('li')].map((li) => li.textContent)
    const links = [...view.querySelectorAll('a')].map((a) => a.getAttribute('href'))

    expect(status).not.toBeNull()
    expect(items[0]).toContain('rust-growth')
    expect(items[0]).toMatch(/grew from 100.0 MiB to 300.0 MiB, threshold \+50.0 MiB or \+25%/u)
    expect(items[1]).toContain('/home/u/api')
    expect(items[1]).toContain('threshold +50.0 MiB.')
    expect(items[2]).toContain('the scanned folder')
    expect(items[2]).toContain('threshold +25%.')
    expect(links).toEqual([
      '/cleanup?ecosystem=rust',
      `/cleanup?project=${encodeURIComponent('/home/u/api')}`,
      '/analysis',
    ])
  })

  it('has no clean action', async () => {
    const view = await render([alert({})])
    expect(view.querySelectorAll('button')).toHaveLength(0)
    expect(view.textContent).not.toMatch(/clean now|trash|delete/iu)
  })

  it('renders nothing without alerts', async () => {
    expect((await render([])).innerHTML).toBe('')
    expect((await render()).innerHTML).toBe('')
  })
})
