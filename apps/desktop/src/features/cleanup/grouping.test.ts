import type { Candidate } from '@dclean/api'
import type { RowSelectionState } from '@tanstack/react-table'
import { describe, expect, it } from 'vitest'

import { buildPreferCommandRequests } from './clean-actions.ts'
import {
  applySelectionPreset,
  buildGroups,
  commonPathPrefix,
  flattenGroups,
  groupCheckState,
  toggleGroupSelection,
} from './grouping.ts'

function candidate(path: string, extra: Partial<Candidate> = {}): Candidate {
  return {
    path,
    size: 100,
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
      name: path.split('/').at(-2) ?? '',
      source: 'marker',
      checkout: null,
      reason: null,
    },
    guard: null,
    ...extra,
  }
}

const ITEMS: Candidate[] = [
  candidate('/Users/dev/work/web/node_modules', { size: 500 }),
  candidate('/Users/dev/work/web/.next', {
    size: 300,
    rule_id: 'nextjs',
    rule_name: 'Next.js',
    safety: 'caution',
  }),
  candidate('/Users/dev/work/api/target', {
    size: 900,
    rule_id: 'cargo',
    rule_name: 'Cargo',
    ecosystem: 'rust',
    clean_cmd: 'cargo clean',
    docs_url: null,
  }),
  candidate('/Users/dev/work/api/node_modules', { size: 200 }),
]

describe('buildGroups', () => {
  it('groups by project with aggregate sizes and safety breakdown sorted largest first', () => {
    const groups = buildGroups(ITEMS, 'project')
    expect(groups.map((g) => g.label)).toEqual(['api', 'web'])
    expect(groups[0]?.totalSize).toBe(1100)
    expect(groups[0]?.safetyCounts).toEqual({ safe: 2, caution: 0, dangerous: 0 })
    expect(groups[1]?.totalSize).toBe(800)
    expect(groups[1]?.safetyCounts).toEqual({ safe: 1, caution: 1, dangerous: 0 })
  })

  it('groups by ecosystem', () => {
    const groups = buildGroups(ITEMS, 'ecosystem')
    expect(groups.map((g) => g.label)).toEqual(['JavaScript', 'Rust'])
    expect(groups[0]?.totalSize).toBe(1000)
    expect(groups[1]?.totalSize).toBe(900)
  })

  it('groups by rule', () => {
    const groups = buildGroups(ITEMS, 'rule')
    expect(groups.map((g) => g.label)).toEqual(['Cargo', 'Node.js', 'Next.js'])
    expect(groups[1]?.items.map((item) => item.path)).toEqual([
      '/Users/dev/work/web/node_modules',
      '/Users/dev/work/api/node_modules',
    ])
  })
})

describe('flattenGroups', () => {
  it('hides items inside collapsed groups while keeping headers', () => {
    const groups = buildGroups(ITEMS, 'project')
    const expanded = flattenGroups(groups, new Set())
    expect(expanded).toHaveLength(6)

    const collapsed = flattenGroups(groups, new Set([groups[0]?.key ?? '']))
    expect(collapsed).toHaveLength(4)
    expect(collapsed[0]?.kind).toBe('group')
    expect(collapsed[1]?.kind).toBe('group')
  })

  it('lists the items outside any checkout after the checkouts of their group', () => {
    const git = { key: '/r/app', name: 'app', source: 'git' as const, reason: null }
    const inside = candidate('/r/app/node_modules', { group: { ...git, checkout: '/r/app' } })
    const loose = candidate('/r/app/.cache', {
      group: { ...git, source: 'marker', checkout: null },
    })
    const rows = flattenGroups(buildGroups([inside, loose], 'project'), new Set())
    expect(rows.map((r) => (r.kind === 'candidate' ? r.candidate.path : r.kind))).toEqual([
      'group',
      'checkout',
      '/r/app/node_modules',
      '/r/app/.cache',
    ])
  })
})

describe('tri-state group checkbox', () => {
  it('reports unchecked, indeterminate, and checked and toggles the whole group', () => {
    const [group] = buildGroups(ITEMS, 'project')
    expect(group).toBeDefined()
    if (group === undefined) {
      return
    }
    expect(groupCheckState(group, {})).toBe('unchecked')

    const partial: RowSelectionState = { '/Users/dev/work/api/target': true }
    expect(groupCheckState(group, partial)).toBe('indeterminate')

    const selectedAll = toggleGroupSelection(group, partial)
    expect(groupCheckState(group, selectedAll)).toBe('checked')

    const cleared = toggleGroupSelection(group, selectedAll)
    expect(groupCheckState(group, cleared)).toBe('unchecked')
  })
})

describe('commonPathPrefix', () => {
  it('finds the shared directory prefix and ignores single paths', () => {
    expect(commonPathPrefix(ITEMS.map((item) => item.path))).toBe('/Users/dev/work/')
    expect(commonPathPrefix(['/Users/dev/work/web/node_modules'])).toBe('')
    expect(commonPathPrefix(['/a/x', '/b/y'])).toBe('')
  })
})

describe('applySelectionPreset', () => {
  const stale = new Map<string, number>([['/Users/dev/work/web', 45]])

  it('supports safe, stale, visible, invert, and clear presets', () => {
    expect(Object.keys(applySelectionPreset('safe', ITEMS, {}, stale))).toEqual([
      '/Users/dev/work/web/node_modules',
      '/Users/dev/work/api/target',
      '/Users/dev/work/api/node_modules',
    ])
    expect(Object.keys(applySelectionPreset('stale', ITEMS, {}, stale))).toEqual([
      '/Users/dev/work/web/node_modules',
      '/Users/dev/work/web/.next',
    ])
    expect(Object.keys(applySelectionPreset('visible', ITEMS, {}, stale))).toHaveLength(4)
    expect(
      Object.keys(
        applySelectionPreset('invert', ITEMS, { '/Users/dev/work/api/target': true }, stale),
      ),
    ).toEqual([
      '/Users/dev/work/web/node_modules',
      '/Users/dev/work/web/.next',
      '/Users/dev/work/api/node_modules',
    ])
    expect(
      applySelectionPreset('clear', ITEMS, { '/Users/dev/work/api/target': true }, stale),
    ).toEqual({})
  })
})

describe('buildPreferCommandRequests', () => {
  it('uses command when clean_cmd is present and falls back to trash for the rest', () => {
    expect(buildPreferCommandRequests(ITEMS, 'trash')).toEqual([
      { path: '/Users/dev/work/web/node_modules', action: 'trash' },
      { path: '/Users/dev/work/web/.next', action: 'trash' },
      { path: '/Users/dev/work/api/target', action: 'command' },
      { path: '/Users/dev/work/api/node_modules', action: 'trash' },
    ])
  })
})
