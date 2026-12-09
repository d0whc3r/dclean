// @vitest-environment happy-dom
import type { RuleView } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { RuleActions } from './RuleActions'
import { OriginBadge } from './RuleCells'
import { RuleWorkspace } from './RuleWorkspace'

const api = vi.hoisted(() => ({
  testRule: vi.fn(() => Promise.reject(new Error('rule "x": "~" is the home folder'))),
  saveRule: vi.fn(() => Promise.resolve(null)),
  deleteRule: vi.fn(() => Promise.resolve(null)),
  approveRule: vi.fn(() => Promise.resolve(null)),
  exportRules: vi.fn(() => Promise.resolve('')),
  saveRules: vi.fn(() => Promise.resolve(true)),
  importRules: vi.fn(() => Promise.resolve([])),
  setRuleEnabled: vi.fn(() => Promise.resolve(null)),
}))
vi.mock('@dclean/api', () => ({ api }))
const toast = vi.hoisted(() => Object.assign(vi.fn(), { warning: vi.fn() }))
vi.mock('sonner', () => ({ toast }))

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
    state_reason: 'the last scan found no match',
    ...patch,
  }
}

const RULES = [
  view('cargo'),
  view('myzig', { origin: 'custom', file: 'myzig.toml' }),
  view('bazel', { origin: 'proposed', file: 'proposed-bazel.toml', enabled: false }),
]

function render(node: React.ReactNode = <RuleWorkspace rules={RULES} />) {
  const host = document.createElement('div')
  document.body.append(host)
  act(() => {
    createRoot(host).render(
      <QueryClientProvider client={new QueryClient()}>{node}</QueryClientProvider>,
    )
  })
}

function click(name: string) {
  const found = [...document.querySelectorAll('button')].find(
    (b) => b.textContent === name || b.getAttribute('aria-label') === name,
  )
  if (found === undefined) {
    throw new Error(`no button ${name}: ${document.body.textContent}`)
  }
  act(() => {
    found.click()
  })
}

afterEach(() => {
  document.body.innerHTML = ''
  vi.clearAllMocks()
})

describe('RuleWorkspace', () => {
  it('names the origin of a rule', () => {
    render(RULES.map((rule) => <OriginBadge key={rule.id} rule={rule} />))
    expect(document.body.textContent).toBe('Built-inCustomProposed')
    expect(document.querySelector('[title="rules.d/myzig.toml"]')).not.toBeNull()
  })

  it('shows the banner of the proposed rules, and its button filters by origin', () => {
    render()
    expect(document.body.textContent).toContain('rule proposed by an AI client waits for review')
    expect(document.body.textContent).toContain('Other rules3')
    click('Show proposed rules')
    expect(document.body.textContent).toContain('Other rules1')
  })

  it('opens the editor, and the preview shows the reason of an invalid draft', async () => {
    render()
    click('New rule')
    expect(document.body.textContent).toContain('New rule')
    await vi.waitFor(() => {
      expect(document.body.textContent).toContain('is the home folder')
    })
    expect(api.saveRule).not.toHaveBeenCalled()
  })

  it('exports the selected rules and warns about a rule with a clean command', async () => {
    const rules = [view('cargo', { clean_cmd: 'cargo clean' }), view('myzig', { origin: 'custom' })]
    render(<RuleWorkspace rules={rules} />)
    const exportButton = [...document.querySelectorAll('button')].find(
      (b) => b.textContent === 'Export selected',
    )
    expect(exportButton?.disabled).toBe(true)
    const all = document.querySelector<HTMLElement>('[aria-label="Select all shown rules"]')
    act(() => {
      all?.click()
    })
    click('Export selected')
    await vi.waitFor(() => {
      expect(api.saveRules).toHaveBeenCalledWith(['cargo', 'myzig'])
    })
    await vi.waitFor(() => {
      expect(toast.warning).toHaveBeenCalledWith(
        expect.stringContaining('cargo has a clean command'),
      )
    })
    expect(toast.warning.mock.calls[0]?.[0]).toContain('loads only from rules.d')
  })

  it('asks before it deletes a custom rule, and names the rule', async () => {
    render(<RuleActions rule={RULES[1]} onEdit={() => {}} />)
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
})
