import type { Candidate } from '@dclean/api'
import { QueryClient } from '@tanstack/react-query'
import { afterEach, describe, expect, it } from 'vitest'

import { DEFAULT_FILTERS } from './filters.ts'
import { cleanupGuiLink } from './gui-link.ts'
import { candidatesQuery } from './queries.ts'
import { setFilters, setRowSelection } from './view.ts'

function candidate(path: string, size: number, extra: Partial<Candidate> = {}): Candidate {
  return {
    path,
    size,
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

afterEach(() => {
  setFilters(DEFAULT_FILTERS)
  setRowSelection({})
})

describe('cleanupGuiLink contract', () => {
  it('applies set_filter and select and reports shown, selected, and selected_bytes', () => {
    const queryClient = new QueryClient()
    const items = [
      candidate('/p/web/node_modules', 500),
      candidate('/p/api/target', 900, { ecosystem: 'rust', rule_id: 'cargo', rule_name: 'Cargo' }),
      candidate('/p/old/.venv', 300, { safety: 'dangerous' }),
    ]
    queryClient.setQueryData(candidatesQuery.queryKey, items)

    cleanupGuiLink.apply({
      cmd: 'set_filter',
      filter: { query: null, safety: null, ecosystem: 'rust', min_bytes: null },
    })
    cleanupGuiLink.apply({
      cmd: 'select',
      paths: ['/p/api/target', '/p/web/node_modules'],
    })

    const report = cleanupGuiLink.report(queryClient)
    expect(report.shown).toBe(1)
    expect(report.filter).toEqual({
      query: '',
      safety: ['safe', 'caution'],
      ecosystem: 'rust',
      min_bytes: 0,
    })
    expect(report.selected).toEqual(['/p/web/node_modules', '/p/api/target'])
    expect(report.selected_bytes).toBe(1400)
  })
})
