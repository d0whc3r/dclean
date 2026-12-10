// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest'

import { appColumns } from '@/features/apps/app-columns'
import { cacheColumns } from '@/features/caches/cache-columns'
import { candidateColumns } from '@/features/cleanup/candidate-columns'
import { COLUMNS as HISTORY } from '@/features/history/cleanup-columns'
import { COLUMNS as CALLS } from '@/features/mcp/call-columns'
import { ruleColumns } from '@/features/rules/rule-columns'
import { middlePath } from '@/lib/format'
import { widthStep } from '@/lib/width-step'

import { columnSize, gridTracks, visibleColumns } from './columns'

// The column cells import the UI client, which the column definitions do not call.
vi.mock('@dclean/api', () => ({ api: {} }))

const COLUMNS = [
  { id: 'select', size: 40 },
  { id: 'size', size: 100 },
  { id: 'rule', size: 160, priority: 1 },
  { id: 'safety', size: 100, priority: 2 },
  { id: 'path', size: 200 },
]

const noop = () => {}

describe('widthStep', () => {
  it('names the step of a main content width', () => {
    expect(widthStep(1440)).toBe('wide')
    expect(widthStep(1200)).toBe('wide')
    expect(widthStep(1199)).toBe('medium')
    expect(widthStep(1024)).toBe('medium')
    expect(widthStep(880)).toBe('medium')
    expect(widthStep(879)).toBe('narrow')
    expect(widthStep(760)).toBe('narrow')
  })
})

describe('visibleColumns', () => {
  it('shows every column when they fit', () => {
    expect(visibleColumns(COLUMNS, 600, 'wide')).toEqual({})
    expect(visibleColumns(COLUMNS, 600, 'medium')).toEqual({})
  })

  it('hides the column with the highest priority first', () => {
    expect(visibleColumns(COLUMNS, 599, 'wide')).toEqual({ safety: false })
    expect(visibleColumns(COLUMNS, 500, 'medium')).toEqual({ safety: false })
  })

  it('hides the next column when the first is not enough', () => {
    expect(visibleColumns(COLUMNS, 499, 'medium')).toEqual({ safety: false, rule: false })
  })

  it('never hides a column without a priority', () => {
    expect(visibleColumns(COLUMNS, 0, 'medium')).toEqual({ safety: false, rule: false })
  })

  it('hides every column with a priority at the narrow step, even when they fit', () => {
    expect(visibleColumns(COLUMNS, 2000, 'narrow')).toEqual({ safety: false, rule: false })
  })

  it('counts a resized column with its new size', () => {
    const wide = [...COLUMNS.slice(0, -1), { id: 'path', size: 400 }]
    expect(visibleColumns(wide, 700, 'wide')).toEqual({ safety: false })
  })
})

describe('the columns of every table', () => {
  const tables = {
    cleanup: {
      columns: candidateColumns(1, noop, '', new Map()),
      keep: ['select', 'size', 'path'],
    },
    caches: {
      columns: cacheColumns({
        busy: false,
        onTrash: noop,
        onRun: noop,
        onExplore: noop,
        onRemoveItems: noop,
      }),
      keep: ['size', 'action'],
    },
    apps: { columns: appColumns(noop), keep: ['name', 'total'] },
    rules: {
      columns: ruleColumns(noop, noop, noop, noop),
      keep: ['select', 'enabled', 'rule', 'actions'],
    },
    history: { columns: HISTORY, keep: ['freed'] },
    calls: { columns: CALLS, keep: ['trashed'] },
  }

  it.each(Object.entries(tables))(
    'keep the sizes, the selection, and the main action of %s at every step',
    (_, { columns, keep }) => {
      const hideable = columns.map((column) => ({
        id: column.id,
        size: column.size,
        priority: column.meta.priority,
      }))
      const hidden = Object.keys(visibleColumns(hideable, 0, 'narrow'))
      expect(hidden.length).toBeGreaterThan(0)
      for (const id of keep) {
        expect(columns.map((column) => column.id)).toContain(id)
        expect(hidden).not.toContain(id)
      }
    },
  )
})

describe('gridTracks', () => {
  it('gives the free width to the column that grows', () => {
    expect(
      gridTracks([
        { id: 'size', size: 96 },
        { id: 'path', size: 160, grow: true },
      ]),
    ).toBe('96px minmax(160px,1fr)')
  })

  it('gives it to the widest column when the one that grows is hidden', () => {
    expect(
      gridTracks([
        { id: 'cache', size: 200 },
        { id: 'size', size: 96 },
      ]),
    ).toBe('minmax(200px,1fr) 96px')
  })
})

describe('middlePath', () => {
  it('keeps the last two names apart from the start', () => {
    expect(middlePath('/Users/ana/projects/web/node_modules')).toEqual({
      head: '/Users/ana/projects/',
      tail: 'web/node_modules',
    })
    expect(middlePath('~/a/b/c', 1)).toEqual({ head: '~/a/b/', tail: 'c' })
  })

  it('keeps a short path whole in the tail', () => {
    expect(middlePath('/tmp')).toEqual({ head: '', tail: '/tmp' })
    expect(middlePath('target')).toEqual({ head: '', tail: 'target' })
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
