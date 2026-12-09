import type { Candidate } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import {
  countShown,
  DEFAULT_FILTERS,
  linkedFilters,
  mergeFilter,
  toFilter,
  withFilter,
} from './filters.ts'

function candidate(path: string, extra: Partial<Candidate> = {}): Candidate {
  return {
    path,
    size: 1024 ** 3,
    logical_bytes: 0,
    reclaimable_bytes: 0,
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
    group: {
      key: path.replace(/\/[^/]+$/u, ''),
      name: '',
      source: 'marker',
      checkout: null,
      reason: null,
    },
    guard: null,
    ...extra,
  }
}

describe('countShown', () => {
  const items = [
    candidate('/p/web/node_modules'),
    candidate('/p/api/target', { ecosystem: 'rust', size: 10 }),
    candidate('/p/data/.venv', { safety: 'dangerous' }),
  ]

  it('hides dangerous items by default', () => {
    expect(countShown(items, DEFAULT_FILTERS)).toBe(2)
  })

  it('combines the search with the ecosystem and size column filters', () => {
    expect(countShown(items, { ...DEFAULT_FILTERS, globalFilter: ' API ' })).toBe(1)
    expect(countShown(items, withFilter(DEFAULT_FILTERS, 'rule', 'js'))).toBe(1)
    expect(countShown(items, withFilter(DEFAULT_FILTERS, 'size', 100))).toBe(1)
  })

  it('matches the project group key only as a whole', () => {
    const git = { name: 'app', source: 'git' as const, reason: null }
    const wt = candidate('/tmp/wt/node_modules', {
      group: { ...git, key: '/r/app', checkout: '/tmp/wt' },
    })
    const search = (globalFilter: string) => countShown([wt], { ...DEFAULT_FILTERS, globalFilter })
    expect(search('/r/app')).toBe(1)
    expect(search('/r/ap')).toBe(0)
    expect(search('/r')).toBe(0)
    expect(search('/tmp/w')).toBe(1)
  })

  it('shows nothing when no safety level is chosen, and everything without a safety filter', () => {
    expect(countShown(items, withFilter(DEFAULT_FILTERS, 'safety', []))).toBe(0)
    expect(countShown(items, withFilter(DEFAULT_FILTERS, 'safety'))).toBe(3)
  })
})

describe('the GUI link Filter and the table filter state', () => {
  it('maps each Filter field onto the global filter or a column filter', () => {
    const merged = mergeFilter(DEFAULT_FILTERS, {
      query: 'api',
      safety: ['dangerous'],
      ecosystem: 'rust',
      min_bytes: 100,
    })
    expect(merged.globalFilter).toBe('api')
    expect(merged.columnFilters).toEqual(
      expect.arrayContaining([
        { id: 'safety', value: ['dangerous'] },
        { id: 'rule', value: 'rust' },
        { id: 'size', value: 100 },
      ]),
    )
  })

  it('keeps a filter for a null field, and removes it for an empty ecosystem or a zero size', () => {
    const narrowed = mergeFilter(DEFAULT_FILTERS, {
      query: null,
      safety: null,
      ecosystem: 'js',
      min_bytes: 100,
    })
    const cleared = mergeFilter(narrowed, {
      query: null,
      safety: null,
      ecosystem: '',
      min_bytes: 0,
    })
    expect(cleared).toEqual(DEFAULT_FILTERS)
  })

  it('round-trips through toFilter', () => {
    const merged = mergeFilter(DEFAULT_FILTERS, {
      query: 'api',
      safety: null,
      ecosystem: null,
      min_bytes: 100,
    })
    expect(toFilter(merged)).toEqual({
      query: 'api',
      safety: ['safe', 'caution'],
      ecosystem: '',
      min_bytes: 100,
    })
    expect(mergeFilter(DEFAULT_FILTERS, toFilter(merged))).toEqual(merged)
  })

  it('reports every safety level when the table has no safety filter', () => {
    expect(toFilter({ globalFilter: '', columnFilters: [] }).safety).toEqual([
      'safe',
      'caution',
      'dangerous',
    ])
  })
})

describe('rule_link_', () => {
  it('rule_link_ keeps only the candidates of the rule, not a path or project that names it', () => {
    const items = [
      candidate('/p/web/node_modules'),
      candidate('/p/node-tools/target', { rule_id: 'cargo', rule_name: 'Rust (Cargo)' }),
      candidate('/p/app/node/.venv', { rule_id: 'venv', project: '/p/node' }),
    ]
    const filters = linkedFilters({ rule: 'node', safety: 'safe' })
    expect(filters?.globalFilter).toBe('')
    expect(filters === null ? 0 : countShown(items, filters)).toBe(1)
    expect(linkedFilters({ rule: 'cargo' })?.columnFilters).toContainEqual({
      id: 'path',
      value: 'cargo',
    })
    expect(linkedFilters({})).toBeNull()
  })
})
