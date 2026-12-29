// @vitest-environment happy-dom
import type { AppState, Candidate, ImportedScan, TreeEntry } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
} from '@tanstack/react-router'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { explorerSearch } from '@/lib/links'
import { stateQuery } from '@/lib/section-queries'

import { Explorer } from './Explorer'

const ROOT = '/home/u/w'

function entry(node: number, name: string): TreeEntry {
  return {
    node,
    name,
    size: 4096 * node,
    is_dir: true,
    descendants: 1,
    cleanable_bytes: 0,
    ecosystem: null,
    files: 1,
    newest_mtime: null,
  }
}

/** A tool cache of this machine at a path that the export also recorded. */
function cache(path: string): Candidate {
  return {
    path,
    size: 1,
    logical_bytes: 0,
    reclaimable_bytes: 0,
    estimated: false,
    size_notes: [],
    rule_id: 'npm-cache',
    rule_name: 'npm cache',
    ecosystem: 'js',
    safety: 'safe',
    marker: null,
    clean_cmd: 'npm cache clean --force',
    docs_url: null,
    items: [],
    restore: 'npm install',
    report_only: false,
    project: null,
    group: { key: '/', name: '', source: 'folder', checkout: null, reason: null },
    guard: null,
  }
}

const api = vi.hoisted(() => ({
  getState: vi.fn(),
  listChildren: vi.fn(),
  nodePath: vi.fn(),
  entryAt: vi.fn(),
  listCandidates: vi.fn(),
  listCaches: vi.fn(),
  listApps: vi.fn(),
  ruleDraftFrom: vi.fn(),
  saveScanExport: vi.fn(),
  openScanExport: vi.fn(),
}))
const toast = vi.hoisted(() => vi.fn())
vi.mock('sonner', () => ({ toast }))
// A small limit, so the test picks a small file over it.
vi.mock('@dclean/api', () => ({ api, ApiError: class extends Error {}, MAX_EXPORT_BYTES: 8 }))
// happy-dom lays out nothing, so the list shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    scrollToIndex: () => {},
  }),
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function state(imported: ImportedScan | null): AppState {
  return {
    version: '0.6.1',
    root: '/home/u',
    scanning: false,
    summary: {
      total_bytes: 12_288,
      entries: 3,
      unreadable: 0,
      unreadable_paths: [],
      cleanable_bytes: 0,
      candidates: 0,
      duration_ms: 0,
    },
    error: null,
    outcome: 'finished',
    imported,
  }
}

async function render(imported: ImportedScan | null) {
  api.getState.mockResolvedValue(state(imported))
  api.listChildren.mockResolvedValue([entry(2, 'cache'), entry(1, 'src')])
  api.nodePath.mockResolvedValue([{ node: 0, name: ROOT }])
  api.listCandidates.mockResolvedValue([])
  api.listCaches.mockResolvedValue([cache(`${ROOT}/cache`)])
  api.listApps.mockResolvedValue([])
  const root = createRootRoute()
  const explorer = createRoute({
    getParentRoute: () => root,
    path: '/explorer',
    validateSearch: explorerSearch,
    component: Explorer,
  })
  const router = createRouter({
    routeTree: root.addChildren([explorer]),
    history: createMemoryHistory({ initialEntries: ['/explorer'] }),
  })
  const client = new QueryClient()
  client.setQueryData(stateQuery.queryKey, state(imported))
  const host = document.createElement('div')
  document.body.append(host)
  await act(async () => {
    createRoot(host).render(
      <QueryClientProvider client={client}>
        <RouterProvider router={router} />
      </QueryClientProvider>,
    )
    await router.load()
  })
  await vi.waitFor(() => expect(host.querySelector('[role="row"][data-index]')).not.toBeNull())
  return host
}

function buttons(host: HTMLElement): string[] {
  return [...host.querySelectorAll('button')].map((b) => b.textContent)
}

function links(host: HTMLElement): string[] {
  return [...host.querySelectorAll('a')].map((a) => a.getAttribute('aria-label') ?? '')
}

afterEach(() => {
  vi.useRealTimers()
  document.body.replaceChildren()
  vi.clearAllMocks()
})

describe('Explorer of a scan export', () => {
  it('offers the actions for the paths of a scan of this machine', async () => {
    const host = await render(null)
    await vi.waitFor(() => expect(links(host)).toContain('Clean cache in Tool caches'))
    expect(buttons(host)).toContain('New rule from this folder')
    expect(host.querySelector('[role="status"]')?.textContent ?? '').not.toContain('export')
  })

  it('marks the export and has no action for a path, also for one that exists here', async () => {
    const host = await render({ root: ROOT, scanned_at: '2026-12-07T10:00:00Z', cached: false })
    // Wait for the cache list, so a missing link is not only a list that is still loading.
    await vi.waitFor(() => expect(api.listCaches).toHaveBeenCalled())
    await act(async () => {
      await Promise.resolve()
    })
    const note = [...host.querySelectorAll('[role="status"]')].map((n) => n.textContent).join()
    expect(note).toContain(`Read-only scan export of ${ROOT}`)
    expect(note).toContain('recorded 2026-12-07 10:00:00 UTC')
    expect(links(host).filter((l) => l.startsWith('Clean ') || l.startsWith('Uninstall '))).toEqual(
      [],
    )
    expect(buttons(host)).not.toContain('New rule from this folder')
    expect(host.textContent).toContain('src')
  })

  it('shows the age of the cached scan', async () => {
    vi.useFakeTimers({ now: Date.parse('2026-12-07T13:00:10Z'), toFake: ['Date'] })
    const host = await render({ root: ROOT, scanned_at: '2026-12-07T10:00:00Z', cached: true })
    const note = [...host.querySelectorAll('[role="status"]')].map((n) => n.textContent).join()
    expect(note).toContain(`The last scan of ${ROOT}, 3 hours ago.`)
    expect(note).not.toContain('export')
    expect(buttons(host)).not.toContain('New rule from this folder')
  })

  it('says that the export holds the full paths before it saves the file', async () => {
    api.saveScanExport.mockResolvedValue(true)
    const host = await render(null)
    const open = [...host.querySelectorAll('button')].find((b) => b.textContent === 'Export scan')
    await act(async () => {
      open?.click()
      await Promise.resolve()
    })
    const dialog = await vi.waitFor(() => {
      const found = document.querySelector('[role="dialog"]')
      expect(found).not.toBeNull()
      return found
    })
    expect(dialog?.textContent).toContain(`The file holds the full path ${ROOT}`)
    expect(api.saveScanExport).not.toHaveBeenCalled()
    const save = [...(dialog?.querySelectorAll('button') ?? [])].find(
      (b) => b.textContent === 'Save export',
    )
    await act(async () => {
      save?.click()
      await Promise.resolve()
    })
    await vi.waitFor(() => expect(api.saveScanExport).toHaveBeenCalledOnce())
  })

  it('refuses a picked file over the limit before it reads or sends it', async () => {
    const host = await render(null)
    const input = host.querySelector<HTMLInputElement>('input[aria-label="Scan export file"]')
    const file = new File(['0123456789'], 'big.json', { type: 'application/json' })
    Object.defineProperty(input, 'files', { value: [file] })
    await act(async () => {
      input?.dispatchEvent(new Event('change', { bubbles: true }))
      await Promise.resolve()
    })
    await vi.waitFor(() => expect(toast).toHaveBeenCalledOnce())
    expect(String(toast.mock.calls[0]?.[0])).toContain(
      'The scan export did not open: big.json has 10 bytes, more than the limit',
    )
    expect(api.openScanExport).not.toHaveBeenCalled()
  })
})
