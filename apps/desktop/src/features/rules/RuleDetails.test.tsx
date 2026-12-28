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

import { Found } from './RuleCells'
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

function view(id: string, patch: Partial<RuleView> = {}): RuleView {
  return {
    id,
    name: `Rule ${id}`,
    summary: 'Matches target folders next to Cargo.toml; safe.',
    safety_note: 'The tool creates it again by itself on the next build or install.',
    description: null,
    ecosystem: 'rust',
    safety: 'safe',
    kind: 'project',
    markers: ['Cargo.toml'],
    dirs: ['target'],
    paths: [],
    clean_cmd: null,
    docs_url: null,
    items: [],
    restore: 'cargo build',
    enabled: true,
    min_age_days: 0,
    min_size: 0,
    keep_newest: 0,
    command_only: false,
    origin: 'builtin',
    file: null,
    found_bytes: 0,
    found_count: 0,
    report_only: false,
    disposition: null,
    state: 'no_match',
    state_reason: 'the last scan found no match',
    ...patch,
  }
}

const GRADLE: Details = {
  rule: view('gradle', {
    name: 'Gradle caches',
    summary: 'Matches 2 cache paths of Gradle caches; caution.',
    description: 'Gradle keeps one folder per version.',
    safety: 'caution',
    safety_note: 'It comes back, but with a large download or some lost local state.',
    kind: 'cache',
    markers: [],
    dirs: [],
    paths: ['~/.gradle/caches', '~/.gradle/wrapper'],
    clean_cmd: 'gradle --stop',
    docs_url: 'https://docs.gradle.org/current/userguide/directory_layout.html',
    restore: 'The next build downloads them again.',
    found_count: 2,
    state: 'found',
    found_bytes: 3 * 1024 ** 3,
  }),
  paths: [
    { path: '~/.gradle/caches', expanded: '/home/u/.gradle/caches', exists: true },
    { path: '~/.gradle/wrapper', expanded: '/home/u/.gradle/wrapper', exists: false },
  ],
  cleaning: 'Moves each match to the Trash, or deletes it when you choose Delete.',
  limits: 'Only matches older than 30 days.',
  source: 'Built into dclean.',
  largest: [{ path: '/home/u/.gradle/caches', bytes: 3 * 1024 ** 3 }],
}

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

function byLabel(label: string): HTMLElement {
  const found = document.querySelector<HTMLElement>(`[aria-label="${label}"]`)
  if (found === null) {
    throw new Error(`no ${label}: ${document.body.textContent}`)
  }
  return found
}

afterEach(() => {
  document.body.innerHTML = ''
  vi.clearAllMocks()
})

describe('RuleDetails', () => {
  it('shows each section, opens the docs, and links the caches of the rule', async () => {
    api.ruleDetails.mockResolvedValue(GRADLE)
    await render(<RuleDetails id="gradle" onClose={() => {}} />)
    await vi.waitFor(() => expect(document.body.textContent).toContain('Last scan'))
    const text = document.body.textContent
    for (const part of [
      'Matches 2 cache paths of Gradle caches; caution.',
      'Gradle keeps one folder per version.',
      '/home/u/.gradle/cachesexists',
      '/home/u/.gradle/wrappermissing',
      'It comes back, but with a large download',
      'Moves each match to the Trash',
      'Restore: The next build downloads them again.',
      'Only matches older than 30 days.',
      'Built into dclean.',
      'https://docs.gradle.org/current/userguide/directory_layout.html',
      '2 matches, 3.0 GiB',
    ]) {
      expect(text).toContain(part)
    }
    expect(byLabel('What it matches')).not.toBeNull()
    expect(byLabel('What cleaning does')).not.toBeNull()
    expect(byLabel('Limits')).not.toBeNull()
    expect(byLabel('Sources')).not.toBeNull()

    const docs = [...document.querySelectorAll('button')].find(
      (b) => b.textContent === 'Documentation of the command',
    )
    act(() => docs?.click())
    await vi.waitFor(() => expect(api.openRuleDocs).toHaveBeenCalledWith('gradle'))

    const link = [...document.querySelectorAll('a')].find(
      (a) => a.textContent === 'Show its caches in Tool caches',
    )
    expect(link?.getAttribute('href')).toBe('/caches?rule=gradle')
  })

  it('shows a failed load with the error and tries again', async () => {
    api.ruleDetails.mockRejectedValue(new Error('no rule with the id gone'))
    await render(<RuleDetails id="gone" onClose={() => {}} />)
    await vi.waitFor(() => expect(document.body.textContent).toContain('no rule with the id gone'))
    const again = [...document.querySelectorAll('button')].find(
      (b) => b.textContent === 'Try again',
    )
    act(() => again?.click())
    await vi.waitFor(() => expect(api.ruleDetails).toHaveBeenCalledTimes(2))
  })

  it('links the matches of a project rule to Cleanup', async () => {
    const cargo = view('cargo', { found_count: 1, found_bytes: 1024, state: 'found' })
    api.ruleDetails.mockResolvedValue({ ...GRADLE, rule: cargo, paths: [], largest: [] })
    await render(<RuleDetails id="cargo" onClose={() => {}} />)
    await vi.waitFor(() => expect(document.body.textContent).toContain('Last scan'))
    expect(document.body.textContent).toContain('Folders named target next to Cargo.toml.')
    const link = [...document.querySelectorAll('a')].find(
      (a) => a.textContent === 'Show its matches in Cleanup',
    )
    expect(link?.getAttribute('href')).toBe('/cleanup?rule=cargo&safety=safe')
  })

  it('tells a rule that was not evaluated apart from a rule with no match', async () => {
    const off = view('off', {
      enabled: false,
      state: 'off',
      state_reason: 'you switched it off',
    })
    api.ruleDetails.mockResolvedValue({ ...GRADLE, rule: off, paths: [], largest: [] })
    await render(<RuleDetails id="off" onClose={() => {}} />)
    await vi.waitFor(() => expect(document.body.textContent).toContain('Last scan'))
    expect(document.body.textContent).toContain('Off: you switched it off.')
    expect(document.body.textContent).not.toContain('No match')
    document.body.innerHTML = ''

    api.ruleDetails.mockResolvedValue({ ...GRADLE, rule: view('none'), paths: [], largest: [] })
    await render(<RuleDetails id="none" onClose={() => {}} />)
    await vi.waitFor(() => expect(document.body.textContent).toContain('Last scan'))
    expect(document.body.textContent).toContain('No match: the last scan found no match.')
  })
})

describe('the rules table', () => {
  const rules = [
    view('cargo', { found_count: 3, found_bytes: 1024 ** 2, state: 'found' }),
    view('pip', { enabled: false, state: 'off', state_reason: 'you switched it off' }),
  ]

  it('shows a match-count badge, and an info hint on hover and focus that opens the details', async () => {
    api.ruleDetails.mockResolvedValue({ ...GRADLE, rule: rules[0] })
    await render(<RuleWorkspace rules={rules} keepKey="0" />)
    const badge = [...document.querySelectorAll('span')].find((b) => b.textContent === '3 matches')
    expect(badge?.querySelector('.sr-only')?.textContent).toBe(' matches')

    const hint = byLabel('Details of the rule Rule cargo')
    act(() => {
      hint.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }))
      hint.dispatchEvent(new MouseEvent('mouseenter'))
      hint.focus()
    })
    await vi.waitFor(() =>
      expect(document.body.textContent).toContain('Matches target folders next to Cargo.toml'),
    )
    expect(hint.tagName).toBe('BUTTON')

    act(() => hint.click())
    await vi.waitFor(() => expect(api.ruleDetails).toHaveBeenCalledWith('cargo'))
    await vi.waitFor(() => expect(document.body.textContent).toContain('Last scan'))
  })

  it('shows the reason of a rule that was not evaluated on focus', async () => {
    await render(
      <Found
        rule={view('pip', { state: 'not_evaluated', state_reason: 'no scan of this machine yet' })}
      />,
    )
    const trigger = document.querySelector('button')
    expect(trigger?.textContent).toBe('not evaluated')
    act(() => trigger?.focus())
    await vi.waitFor(() =>
      expect(document.body.textContent).toContain('Not evaluated: no scan of this machine yet.'),
    )
  })
})
