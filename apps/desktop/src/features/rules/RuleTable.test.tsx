// @vitest-environment happy-dom
import type { RuleView } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'

import { expectGone, expectLive, placeOf, rowWith } from '@/components/data-table/gone-row'

import { RuleTable } from './RuleTable'

const api = vi.hoisted(() => ({
  deleteRule: vi.fn(() => Promise.resolve(null)),
  setRuleEnabled: vi.fn(() => Promise.resolve(null)),
}))
vi.mock('@dclean/api', () => ({ api }))
vi.mock('sonner', () => ({ toast: Object.assign(vi.fn(), { warning: vi.fn() }) }))
// happy-dom lays out nothing, so the table shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    measureElement: () => {},
  }),
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function rule(id: string, patch: Partial<RuleView> = {}): RuleView {
  return {
    id,
    name: `Rule ${id}`,
    summary: '',
    safety_note: '',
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
    restore: '',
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
    state_reason: '',
    ...patch,
  }
}

const CARGO = rule('cargo')
const MYZIG = rule('myzig', { origin: 'custom', file: 'myzig.toml' })
const queryClient = new QueryClient()
let root: Root | null = null

function show(rules: RuleView[]) {
  act(() => {
    root?.render(
      <QueryClientProvider client={queryClient}>
        <RuleTable
          rules={rules}
          onEdit={() => {}}
          selection={{}}
          onSelection={() => {}}
          onDetails={() => {}}
          filters={null}
          filtersActive={false}
          onClearFilters={() => {}}
          keepKey="0"
          goneNote={() => 'Removed'}
        />
      </QueryClientProvider>,
    )
  })
}

function click(name: string) {
  const found = [...document.querySelectorAll('button')].find(
    (b) => b.textContent === name || b.getAttribute('aria-label') === name,
  )
  expect(found, `button ${name}`).toBeDefined()
  act(() => found?.click())
}

afterEach(() => {
  act(() => root?.unmount())
  root = null
  document.body.replaceChildren()
  vi.clearAllMocks()
})

it('asks before it deletes a custom rule, and names the rule', async () => {
  const host = document.createElement('div')
  document.body.append(host)
  root = createRoot(host)
  show([CARGO, MYZIG])
  click('Actions of the rule Rule myzig')
  click('Delete')
  expect(document.body.textContent).toContain('Delete the rule Rule myzig (myzig)?')
  const confirm = [...document.querySelectorAll('[role=alertdialog] button')].find(
    (b) => b.textContent === 'Delete',
  )
  act(() => {
    confirm?.dispatchEvent(new MouseEvent('click', { bubbles: true }))
  })
  await vi.waitFor(() => {
    expect(api.deleteRule).toHaveBeenCalledWith('myzig', expect.anything())
  })
})

it('keeps the Delete dialog of a rule open when its row leaves the table', () => {
  const host = document.createElement('div')
  document.body.append(host)
  root = createRoot(host)
  show([CARGO, MYZIG])
  click('Actions of the rule Rule myzig')
  click('Delete')

  // A switch or a rule change reads the rules again; a row out of view leaves the DOM.
  show([CARGO])

  expect(document.body.textContent).toContain('Delete the rule Rule myzig (myzig)?')
})

it('keeps a deleted rule in its place, disabled', () => {
  const host = document.createElement('div')
  document.body.append(host)
  root = createRoot(host)
  const after = rule('zz-after')
  show([CARGO, MYZIG, after])
  const place = placeOf('Rule zz-after')
  show([CARGO, after])

  expect(placeOf('Rule zz-after')).toBe(place)
  expectGone(rowWith('Rule myzig'), 'Removed')
  expectLive(rowWith('Rule zz-after'))
})
