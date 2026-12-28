// @vitest-environment happy-dom
import type { Candidate, ProjectGroup } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'

import { matchesQuery } from './filters'
import { GroupedCandidateTable } from './GroupedCandidateTable'
import { buildGroups, flattenGroups } from './grouping'

vi.mock('@dclean/api', () => ({ api: {} }))

// happy-dom lays out nothing, so the table shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    measureElement: () => {},
  }),
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const MIB = 1024 ** 2

const REPO: ProjectGroup = {
  key: '/src/app',
  name: 'app',
  source: 'git',
  checkout: '/src/app',
  reason: null,
}

function candidate(path: string, size: number, group: ProjectGroup): Candidate {
  return {
    path,
    size,
    logical_bytes: size,
    reclaimable_bytes: size,
    estimated: false,
    size_notes: [],
    rule_id: 'node',
    rule_name: 'Node.js',
    ecosystem: 'js',
    safety: 'safe',
    marker: 'package.json',
    clean_cmd: null,
    docs_url: null,
    items: [],
    restore: 'npm install',
    report_only: false,
    project: path.replace(/\/[^/]+$/u, ''),
    group,
    guard: null,
  }
}

const ITEMS = [
  candidate('/src/app/web/node_modules', 400 * MIB, REPO),
  candidate('/wt/feature/node_modules', 300 * MIB, { ...REPO, checkout: '/wt/feature' }),
  candidate('/src/app/api/node_modules', 100 * MIB, REPO),
  candidate('/src/loose/node_modules', 50 * MIB, {
    key: '/src/loose',
    name: 'loose',
    source: 'marker',
    checkout: null,
    reason: 'no Git metadata in the project or a folder above it',
  }),
]

let host: HTMLDivElement | null = null

afterEach(() => {
  host?.remove()
  host = null
})

function render(): HTMLDivElement {
  host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  act(() => {
    root.render(
      <QueryClientProvider client={new QueryClient()}>
        <GroupedCandidateTable
          groups={buildGroups(ITEMS, 'project')}
          gone={new Set()}
          collapsed={new Set()}
          selection={{}}
          current={null}
          sharedPrefix=""
          staleProjects={new Map()}
          onToggleGroup={() => {}}
          onSelectionChange={() => {}}
          onCurrent={() => {}}
        />
      </QueryClientProvider>,
    )
  })
  return host
}

it('puts the main checkout and a linked worktree in one project, with each checkout total', () => {
  const [repo, loose] = buildGroups(ITEMS, 'project')

  expect(repo?.key).toBe('project:/src/app')
  expect(repo?.totalSize).toBe(800 * MIB)
  expect(repo?.checkouts.map((c) => [c.path, c.items.length, c.totalSize])).toEqual([
    ['/src/app', 2, 500 * MIB],
    ['/wt/feature', 1, 300 * MIB],
  ])
  expect(loose?.source).toBe('marker')
  expect(loose?.checkouts).toEqual([])
  expect(flattenGroups(buildGroups(ITEMS, 'project'), new Set()).map((r) => r.kind)).toEqual([
    'group',
    'checkout',
    'candidate',
    'candidate',
    'checkout',
    'candidate',
    'group',
    'candidate',
  ])
})

it('shows each checkout path and its total under the project total', () => {
  const rows = [...render().querySelectorAll('[role="row"]')].map((row) =>
    row.textContent?.replaceAll(/\s+/gu, ' ').trim(),
  )

  expect(rows[0]).toContain('app')
  expect(rows[0]).toContain('800.0 MiB')
  expect(rows[0]).toContain('Git, 2 checkouts')
  expect(rows[1]).toContain('Checkout /src/app')
  expect(rows[1]).toContain('500.0 MiB')
  expect(rows[4]).toContain('Checkout /wt/feature')
  expect(rows[4]).toContain('300.0 MiB')
  expect(rows[6]).toContain('Project folder, no Git')
  const note = host?.querySelector('[title^="no Git metadata"]')
  expect(note?.textContent).toBe('Project folder, no Git')
})

it('keeps the linked worktrees when a link filters by the project key', () => {
  const kept = ITEMS.filter((item) => matchesQuery(item, '/src/app'))

  expect(kept.map((item) => item.path)).toContain('/wt/feature/node_modules')
  expect(kept).toHaveLength(3)
})
