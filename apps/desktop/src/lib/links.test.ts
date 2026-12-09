import type { Candidate } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import {
  cachesLinkNote,
  cachesSearch,
  cleanupSearch,
  duplicatesSearch,
  explorerSearch,
  historySearch,
  linkedFilter,
  keepsCache,
  querySearch,
  ruleLinkNote,
} from './links'

describe('cleanupSearch', () => {
  it('keeps the filters of a link and drops a bad value', () => {
    expect(cleanupSearch({ ecosystem: 'rust', safety: 'caution', project: '/p/app' })).toEqual({
      ecosystem: 'rust',
      safety: 'caution',
      project: '/p/app',
    })
    expect(cleanupSearch({ safety: 'scary', ecosystem: 3, project: '' })).toEqual({})
  })
})

describe('linkedFilter', () => {
  it('turns a link into the cleanup filter, one safety level when the link names one', () => {
    expect(linkedFilter({ ecosystem: 'rust' })).toEqual({
      query: '',
      safety: ['safe', 'caution', 'dangerous'],
      ecosystem: 'rust',
      min_bytes: 0,
    })
    expect(linkedFilter({ safety: 'dangerous', project: '/p/app' })).toMatchObject({
      query: '/p/app',
      safety: ['dangerous'],
    })
    expect(linkedFilter({ rule: 'cargo' })).toMatchObject({ query: '' })
    expect(linkedFilter({ path: '/p/app/target' })).toBeNull()
  })
})

describe('the other sections', () => {
  it('read their filters', () => {
    expect(cachesSearch({ ecosystem: 'node', path: 5 })).toEqual({ ecosystem: 'node' })
    expect(cachesSearch({ rule: 'gradle' })).toEqual({ rule: 'gradle' })
    expect(cleanupSearch({ rule: 'cargo' })).toEqual({ rule: 'cargo' })
    expect(querySearch({ q: 'cargo-target' })).toEqual({ q: 'cargo-target' })
    expect(historySearch({ q: 'npm', failed: '1' })).toEqual({ q: 'npm', failed: true })
    expect(historySearch({ failed: '0' })).toEqual({})
    expect(explorerSearch({ node: '4' })).toEqual({ node: 4 })
    expect(explorerSearch({ node: '-1', path: '/p' })).toEqual({ path: '/p' })
    expect(duplicatesSearch({ root: '/p/photos' })).toEqual({ root: '/p/photos' })
    expect(duplicatesSearch({ root: 3 })).toEqual({})
  })
})

function cache(rule_id: string, path: string): Candidate {
  return {
    path,
    size: 1024,
    logical_bytes: 1024,
    reclaimable_bytes: 1024,
    estimated: false,
    size_notes: [],
    rule_id,
    rule_name: rule_id,
    ecosystem: 'js',
    safety: 'safe',
    marker: null,
    clean_cmd: null,
    docs_url: null,
    items: [],
    restore: '',
    report_only: false,
    project: null,
    group: { key: '/', name: '', source: 'folder', checkout: null, reason: null },
    guard: null,
  }
}

describe('rule_link_', () => {
  it('rule_link_ keeps only the caches of the rule, not a path that names it', () => {
    const search = cachesSearch({ rule: 'npm' })
    expect(keepsCache(cache('npm', '/h/.npm/_cacache'), search)).toBe(true)
    expect(keepsCache(cache('pnpm', '/h/.npm-store/npm'), search)).toBe(false)
    expect(keepsCache(cache('pnpm', '/h/x'), cachesSearch({}))).toBe(true)
  })

  it('rule_link_ names the rule in the banner of Cleanup and Tool caches', () => {
    expect(ruleLinkNote('cargo', 'matches')).toBe('The matches of the rule cargo only.')
    expect(cachesLinkNote({ rule: 'npm' })).toBe('The caches of the rule npm only.')
    expect(cachesLinkNote({ ecosystem: 'js' })).toContain('only.')
    expect(cachesLinkNote({})).toBeNull()
  })
})
