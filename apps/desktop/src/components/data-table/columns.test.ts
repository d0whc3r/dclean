import { describe, expect, it } from 'vitest'

import { visibleColumns } from './columns.ts'

const COLUMNS = [
  { id: 'select', minWidth: 40 },
  { id: 'size', minWidth: 100 },
  { id: 'rule', minWidth: 160, priority: 1 },
  { id: 'safety', minWidth: 100, priority: 2 },
  { id: 'path', minWidth: 200 },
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
})
