// @vitest-environment happy-dom
import type { ScanSummary } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import {
  createMemoryHistory,
  createRootRoute,
  createRouter,
  RouterProvider,
} from '@tanstack/react-router'
import { act, type ComponentProps } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it } from 'vitest'

import { IncompleteScan, Summary } from './Summary'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const GIB = 1024 ** 3
const MIB = 1024 ** 2

async function render(props: ComponentProps<typeof Summary>) {
  const router = createRouter({
    routeTree: createRootRoute({ component: () => <Summary {...props} /> }),
    history: createMemoryHistory({ initialEntries: ['/'] }),
  })
  const container = document.createElement('div')
  document.body.append(container)
  await act(async () => {
    createRoot(container).render(
      <QueryClientProvider client={new QueryClient()}>
        <RouterProvider router={router} />
      </QueryClientProvider>,
    )
    await router.load()
  })
  const total = container.querySelector('h1')?.nextElementSibling
  return {
    /** The big reading, with a space between the number and its unit as the user sees it. */
    total: [...(total?.childNodes ?? [])].map((node) => node.textContent).join(' '),
    paragraphs: [...container.querySelectorAll('p')].map((p) => p.textContent),
    status: container.querySelector('[role="status"]'),
    controls: [...container.querySelectorAll('a, button')].map((el) => el.textContent),
  }
}

afterEach(() => {
  document.body.replaceChildren()
})

describe('Summary', () => {
  it('shows live in-progress reclaiming and separates freed vs Trash pending emptying', async () => {
    const view = await render({
      artifactBytes: 2 * GIB,
      cacheBytes: GIB,
      folders: 3,
      activeJobs: 2,
      reclaimingBytes: 512 * MIB,
      freedBytes: 256 * MIB,
      trashedBytes: 128 * MIB,
    })

    expect(view.total).toBe('3.0 GiB')
    expect(view.paragraphs).toContain(
      '2.0 GiB of build artifacts in 3 project folders, and 1.0 GiB in tool caches. Every item names the rule that found it and how it comes back.',
    )
    expect(view.status?.textContent).toBe(
      'Reclaiming 512.0 MiB right now (2 jobs in progress).' +
        'Freed 256.0 MiB this session.' +
        'Moved 128.0 MiB to the Trash (empty the Trash to free it).',
    )
    expect(view.controls).toEqual(['Review cleanup', 'Tool caches'])
  })

  it('omits the live status block when nothing is active, freed, or trashed', async () => {
    const view = await render({ artifactBytes: MIB, cacheBytes: 0, folders: 1 })

    expect(view.total).toBe('1.0 MiB')
    expect(view.status).toBeNull()
  })

  it('counts the Trash in the total and names it apart, with an Empty Trash button', async () => {
    const view = await render({
      artifactBytes: GIB,
      cacheBytes: GIB,
      folders: 2,
      trash: { bytes: GIB, items: 4, accessible: true, dirs: ['/home/u/.Trash'] },
    })

    expect(view.total).toBe('3.0 GiB')
    expect(view.paragraphs).toContain(
      '1.0 GiB of build artifacts in 2 project folders, 1.0 GiB in tool caches, and 1.0 GiB in the Trash. Every item names the rule that found it and how it comes back.',
    )
    expect(view.controls).toEqual(['Review cleanup', 'Tool caches', 'Empty Trash'])
  })
})

function showIncomplete(s: ScanSummary) {
  const container = document.createElement('div')
  document.body.append(container)
  act(() => createRoot(container).render(<IncompleteScan summary={s} />))
  return container
}

describe('IncompleteScan', () => {
  const summary: ScanSummary = {
    total_bytes: 10 * GIB,
    entries: 1000,
    unreadable: 0,
    unreadable_paths: [],
    cleanable_bytes: 0,
    candidates: 0,
    duration_ms: 10,
  }

  it('shows nothing for a complete scan', () => {
    expect(showIncomplete(summary).textContent).toBe('')
  })

  it('lists the denied and the missing paths with the hint, and counts the rest', () => {
    const text = showIncomplete({
      ...summary,
      unreadable: 3,
      unreadable_paths: [
        { path: '/Users/me/Library/Mail', operation: 'read_dir', reason: 'denied' },
        { path: '/Users/me/tmp/x', operation: 'metadata', reason: 'missing' },
      ],
    }).textContent

    expect(text).toContain('The scan is incomplete')
    expect(text).toContain('Permission denied: /Users/me/Library/Mail')
    expect(text).toContain('Gone during the scan: /Users/me/tmp/x')
    expect(text).toContain('and 1 more')
    expect(text).toContain('Full Disk Access')
    expect(text).toContain('never asks for root')
  })
})
