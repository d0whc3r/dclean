import type { HistoryEntry } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import { linkedEntries } from './linked'

function entry(path: string, rule_id: string, ok: boolean): HistoryEntry {
  return {
    at: '2026-12-07T10:00:00Z',
    path,
    method: 'trash',
    freed_bytes: 1,
    ok,
    error: ok ? null : 'busy',
    rule_id,
    ecosystem: 'node',
    project: null,
    safety: 'safe',
    command: null,
  }
}

const ENTRIES = [
  entry('/p/a/node_modules', 'node-modules', true),
  entry('/p/b/node_modules', 'node-modules', false),
  entry('/p/b/target', 'cargo-target', false),
]

describe('linkedEntries', () => {
  it('keeps the failed cleanups of one rule', () => {
    const paths = linkedEntries(ENTRIES, { q: 'node-modules', failed: true }).map((e) => e.path)
    expect(paths).toEqual(['/p/b/node_modules'])
  })

  it('keeps every cleanup without a filter, and matches a path too', () => {
    expect(linkedEntries(ENTRIES, {})).toHaveLength(3)
    expect(linkedEntries(ENTRIES, { q: '/p/b' })).toHaveLength(2)
  })
})
