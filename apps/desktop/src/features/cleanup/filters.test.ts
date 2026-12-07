import type { Candidate } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import { applyFilters, DEFAULT_FILTERS, mergeFilter, toFilter } from './filters.ts'

function candidate(path: string, extra: Partial<Candidate> = {}): Candidate {
  return {
    path,
    size: 1024 ** 3,
    rule_id: 'node',
    rule_name: 'Node.js',
    ecosystem: 'js',
    safety: 'safe',
    marker: 'package.json',
    clean_cmd: null,
    restore: 'npm install',
    project: path.replace(/\/[^/]+$/u, ''),
    ...extra,
  }
}

describe('applyFilters', () => {
  const items = [
    candidate('/p/web/node_modules'),
    candidate('/p/api/target', { ecosystem: 'rust', size: 10 }),
    candidate('/p/data/.venv', { safety: 'dangerous' }),
  ]

  it('hides dangerous items by default', () => {
    expect(applyFilters(items, DEFAULT_FILTERS).map((item) => item.path)).toEqual([
      '/p/web/node_modules',
      '/p/api/target',
    ])
  })

  it('combines the text, ecosystem, and size filters', () => {
    expect(applyFilters(items, { ...DEFAULT_FILTERS, q: ' API ' })).toHaveLength(1)
    expect(applyFilters(items, { ...DEFAULT_FILTERS, ecosystem: 'js' })).toHaveLength(1)
    expect(applyFilters(items, { ...DEFAULT_FILTERS, minBytes: 100 })).toHaveLength(1)
  })
})

describe('mergeFilter', () => {
  it('changes only the fields that the command sets, and round-trips through toFilter', () => {
    const merged = mergeFilter(DEFAULT_FILTERS, {
      query: 'api',
      safety: null,
      ecosystem: null,
      min_bytes: 100,
    })
    expect(merged).toEqual({ ...DEFAULT_FILTERS, q: 'api', minBytes: 100 })
    expect(mergeFilter(DEFAULT_FILTERS, toFilter(merged))).toEqual(merged)
  })
})
