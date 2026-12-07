import { describe, expect, it } from 'vitest'

import { parseSaved } from './saved-state.ts'

describe('parseSaved', () => {
  it('reads every saved part', () => {
    const state = {
      sorting: [{ id: 'size', desc: true }],
      columnSizing: { rule: 240 },
      columnVisibility: { safety: false },
      columnOrder: ['select', 'rule', 'size'],
    }
    expect(parseSaved(JSON.stringify(state))).toEqual(state)
  })

  it('returns nothing for a missing, broken, or wrong value', () => {
    expect(parseSaved(null)).toEqual({})
    expect(parseSaved('{not json')).toEqual({})
    expect(parseSaved('42')).toEqual({})
    expect(parseSaved('[]')).toEqual({})
  })

  it('leaves out only the parts that are not valid', () => {
    const raw = JSON.stringify({
      sorting: [{ id: 'size', desc: 'yes' }],
      columnSizing: { rule: -1 },
      columnVisibility: { safety: 'no' },
      columnOrder: ['select', 2],
      extra: true,
    })
    expect(parseSaved(raw)).toEqual({})
    expect(parseSaved(JSON.stringify({ columnSizing: { rule: 240 }, sorting: 'size' }))).toEqual({
      columnSizing: { rule: 240 },
    })
  })
})
