import { describe, expect, it } from 'vitest'

import {
  cachesSearch,
  cleanupSearch,
  duplicatesSearch,
  explorerSearch,
  historySearch,
  linkedFilter,
  querySearch,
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
    expect(linkedFilter({ path: '/p/app/target' })).toBeNull()
  })
})

describe('the other sections', () => {
  it('read their filters', () => {
    expect(cachesSearch({ ecosystem: 'node', path: 5 })).toEqual({ ecosystem: 'node' })
    expect(querySearch({ q: 'cargo-target' })).toEqual({ q: 'cargo-target' })
    expect(historySearch({ q: 'npm', failed: '1' })).toEqual({ q: 'npm', failed: true })
    expect(historySearch({ failed: '0' })).toEqual({})
    expect(explorerSearch({ node: '4' })).toEqual({ node: 4 })
    expect(explorerSearch({ node: '-1', path: '/p' })).toEqual({ path: '/p' })
    expect(duplicatesSearch({ root: '/p/photos' })).toEqual({ root: '/p/photos' })
    expect(duplicatesSearch({ root: 3 })).toEqual({})
  })
})
