import { describe, expect, it } from 'vitest'

import { columnSize, visibleColumns } from './columns.ts'

const COLUMNS = [
  { id: 'select', size: 40 },
  { id: 'size', size: 100 },
  { id: 'rule', size: 160, priority: 1 },
  { id: 'safety', size: 100, priority: 2 },
  { id: 'path', size: 200 },
]

describe('visibleColumns', () => {
  it('shows every column when they fit', () => {
    expect(visibleColumns(COLUMNS, 600)).toEqual({})
  })

  it('hides the column with the highest priority first', () => {
    expect(visibleColumns(COLUMNS, 599)).toEqual({ safety: false })
    expect(visibleColumns(COLUMNS, 500)).toEqual({ safety: false })
  })

  it('hides the next column when the first is not enough', () => {
    expect(visibleColumns(COLUMNS, 499)).toEqual({ safety: false, rule: false })
  })

  it('never hides a column without a priority', () => {
    expect(visibleColumns(COLUMNS, 0)).toEqual({ safety: false, rule: false })
  })

  it('counts a resized column with its new size', () => {
    const wide = [...COLUMNS.slice(0, -1), { id: 'path', size: 400 }]
    expect(visibleColumns(wide, 700)).toEqual({ safety: false })
  })
})

describe('columnSize', () => {
  it('uses the saved size inside the limits of the column', () => {
    expect(columnSize({ size: 100, minSize: 80, maxSize: 300 })).toBe(100)
    expect(columnSize({ size: 100, minSize: 80, maxSize: 300 }, 200)).toBe(200)
    expect(columnSize({ size: 100, minSize: 80, maxSize: 300 }, 10)).toBe(80)
    expect(columnSize({ size: 100, minSize: 80, maxSize: 300 }, 900)).toBe(300)
  })
})
