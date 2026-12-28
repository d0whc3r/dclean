// @vitest-environment happy-dom
import type { RuleDetails as Details, RuleView } from '@dclean/api'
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

import { cachesSearch, cleanupSearch } from '@/lib/links'

import { RuleDetails } from './RuleDetails'
import { RuleWorkspace } from './RuleWorkspace'

const api = vi.hoisted(() => ({
  ruleDetails: vi.fn(),
  openRuleDocs: vi.fn(() => Promise.resolve(null)),
  setRuleEnabled: vi.fn(() => Promise.resolve(null)),
  testRule: vi.fn(() => Promise.reject(new Error('no preview'))),
}))
vi.mock('@dclean/api', async (original) => ({ ...(await original<object>()), api }))
// happy-dom has no layout, so the table renders every row at once.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count, estimateSize }: { count: number; estimateSize: () => number }) => ({
    getVirtualItems: () =>
      Array.from({ length: count }, (_, index) => ({ index, start: index * estimateSize() })),
    getTotalSize: () => count * estimateSize(),
    measureElement: () => {},
  }),
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const VBOX_SOURCE =
  'https://docs.oracle.com/en/virtualization/virtualbox/7.0/user/TechnicalBackground.html'

function view(id: string, patch: Partial<RuleView> = {}): RuleView {
  return {
    id,
    name: `Rule ${id}`,
    summary: `Matches the cache of ${id}; safe.`,
    safety_note: 'The tool creates it again by itself on the next build or install.',
    description: null,
    ecosystem: 'system',
    safety: 'safe',
    kind: 'cache',
    markers: [],
    dirs: [],
    paths: [`~/.cache/${id}`],
    clean_cmd: null,
    docs_url: null,
    items: [],
    restore: 'The tool downloads it again.',
    enabled: true,
    min_age_days: 0,
    min_size: 0,
    keep_newest: 0,
    command_only: false,
    origin: 'builtin',
    file: null,
    report_only: false,
    disposition: null,
    found_bytes: 0,
    found_count: 0,
    state: 'no_match',
    state_reason: 'the last cache measure found no match',
    ...patch,
  }
}

const VBOX = view('virtualbox-vms', {
  name: 'VirtualBox VMs',
  safety: 'dangerous',
  command_only: true,
  report_only: true,
  disposition: {
    source: VBOX_SOURCE,
    platform: 'macOS and Linux',
    checked: '~/VirtualBox VMs is the default machine folder.',
    clean: 'Report only: the folder holds VM disks.',
  },
  found_count: 1,
  found_bytes: 40 * 1024 ** 3,
  state: 'report_only',
  state_reason: 'the last cache measure found matches that dclean only reports',
})

const RULES = [
  view('pending', { state: 'not_evaluated', state_reason: 'no scan of this machine yet' }),
  view('empty'),
  VBOX,
  view('xcode', {
    enabled: false,
    disposition: { off_reason: 'not verified: no official page names the path' },
    state: 'off',
    state_reason: 'not verified: no official page names the path',
  }),
]

async function render(node: React.ReactNode) {
  const root = createRootRoute({ component: () => node })
  const page = (path: string, validateSearch: (search: Record<string, unknown>) => object) =>
    createRoute({ getParentRoute: () => root, path, validateSearch, component: () => null })
  const router = createRouter({
    routeTree: root.addChildren([page('/cleanup', cleanupSearch), page('/caches', cachesSearch)]),
    history: createMemoryHistory({ initialEntries: ['/'] }),
  })
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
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
}

afterEach(() => {
  document.body.innerHTML = ''
  vi.clearAllMocks()
})

describe('rule states', () => {
  it('shows not evaluated, no match, report only, and off on the Rules page with their reasons', async () => {
    await render(<RuleWorkspace rules={RULES} keepKey="0" />)
    expect(document.body.textContent).toContain('report only')
    expect(document.body.textContent).toContain('40.0 GiB')
    const others = [...document.querySelectorAll('button')].find((b) =>
      b.textContent?.startsWith('Other rules'),
    )
    act(() => others?.click())
    const labels = [...document.querySelectorAll('button')].map((b) => b.getAttribute('aria-label'))
    expect(labels).toContain('not evaluated: no scan of this machine yet')
    expect(labels).toContain('off: not verified: no official page names the path')
    expect(document.body.textContent).toContain('none')
  })

  it('shows the source, the platform, and report only in the rule details', async () => {
    api.ruleDetails.mockResolvedValue({
      rule: VBOX,
      paths: [{ path: '~/VirtualBox VMs', expanded: '/home/u/VirtualBox VMs', exists: true }],
      cleaning: 'Reports only: dclean never moves or deletes the folder.',
      limits: 'No limits: every match is a candidate.',
      source: 'Built into dclean.',
      largest: [{ path: '/home/u/VirtualBox VMs', bytes: 40 * 1024 ** 3 }],
    } satisfies Details)
    await render(<RuleDetails id="virtualbox-vms" onClose={() => {}} />)
    await vi.waitFor(() => expect(document.body.textContent).toContain('Last scan'))
    const text = document.body.textContent
    for (const part of [
      'Check against the documentation',
      VBOX_SOURCE,
      'PlatformmacOS and Linux',
      'Checked~/VirtualBox VMs is the default machine folder.',
      'CleanupReport only: the folder holds VM disks.',
      'report only',
      '1 match, 40.0 GiB, report only: not in the cleanable total',
    ]) {
      expect(text).toContain(part)
    }
  })

  it('shows the off reason of a rule in its details', async () => {
    api.ruleDetails.mockResolvedValue({
      rule: RULES[3],
      paths: [],
      cleaning: '',
      limits: '',
      source: 'Built into dclean.',
      largest: [],
    } satisfies Details)
    await render(<RuleDetails id="xcode" onClose={() => {}} />)
    await vi.waitFor(() => expect(document.body.textContent).toContain('Last scan'))
    expect(document.body.textContent).toContain(
      'Off: not verified: no official page names the path.',
    )
    expect(document.body.textContent).toContain('Off because')
  })
})
