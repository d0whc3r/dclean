// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, useEffect } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'

import { DataTable } from './DataTable'
import type { DataColumn } from './features'
import { expectGone, expectLive, rowWith } from './gone-row'
import { TableToolbar } from './TableToolbar'
import { useDataTable, type DataTableModel } from './useDataTable'

vi.mock('@dclean/api', () => ({ api: {} }))
// happy-dom lays out nothing, so the table shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    measureElement: () => {},
    scrollToIndex: () => {},
  }),
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

interface Item {
  id: string
  size: number
}

const A = { id: 'item-a', size: 30 }
const B = { id: 'item-b', size: 20 }
const C = { id: 'item-c', size: 10 }

const COLUMNS: DataColumn<Item>[] = [
  {
    id: 'name',
    size: 200,
    header: 'Name',
    accessorFn: (item) => item.id,
    enableGlobalFilter: true,
    meta: { label: 'Name' },
    cell: ({ row }) => <button type="button">Clean {row.original.id}</button>,
  },
  {
    id: 'size',
    size: 100,
    header: 'Size',
    accessorFn: (item) => item.size,
    filterFn: (row, _id, least: number) => row.original.size >= least,
    meta: { label: 'Size' },
    cell: ({ row }) => row.original.size,
  },
]
const BY_SIZE = [{ id: 'size', desc: true }]

let root: Root
let model: DataTableModel<Item>

function Table({ rows, keepKey }: { rows: Item[]; keepKey: string | null }) {
  'use no memo'
  const next = useDataTable({
    id: 'kept-rows-test',
    rows,
    columns: COLUMNS,
    getRowId: (item) => item.id,
    initialSort: BY_SIZE,
    keepKey,
    goneNote: () => 'Removed',
  })
  useEffect(() => {
    model = next
  })
  return (
    <>
      <TableToolbar model={next} label="Filter" />
      <DataTable label="Items" model={next} rowHeight={40} />
    </>
  )
}

const client = new QueryClient()

function show(rows: Item[], keepKey: string | null = '0') {
  act(() =>
    root.render(
      <QueryClientProvider client={client}>
        <Table rows={rows} keepKey={keepKey} />
      </QueryClientProvider>,
    ),
  )
}

/** The items in the order of the table. */
function shown(): (string | undefined)[] {
  return [...document.querySelectorAll('[role="row"] button')].flatMap((button) =>
    button.textContent.startsWith('Clean ') ? [button.textContent.slice('Clean '.length)] : [],
  )
}

beforeEach(() => {
  localStorage.clear()
  const host = document.createElement('div')
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  document.body.replaceChildren()
})

it('keeps a row that left the data in its place, disabled, and moves no other row', () => {
  show([A, B, C])
  const place = rowWith('item-b').getAttribute('aria-rowindex')
  show([B, C])

  expect(shown()).toEqual(['item-a', 'item-b', 'item-c'])
  expect(rowWith('item-b').getAttribute('aria-rowindex')).toBe(place)
  expectGone(rowWith('item-a'), 'Removed')
  expectLive(rowWith('item-b'))
})

it('does not count or select a gone row', () => {
  show([A, B, C])
  show([B, C])
  act(() => model.table.toggleAllRowsSelected(true))

  expect(model.table.state.rowSelection).toEqual({ 'item-b': true, 'item-c': true })
  expect(document.body.textContent).toContain('2 shown')
  expect([...(model.table.getColumn('size')?.getFacetedUniqueValues().keys() ?? [])]).toEqual([
    20, 10,
  ])
})

it('keeps the order when a size changes, and shows the new size', () => {
  show([A, B, C])
  show([{ ...A, size: 1 }, B, C])

  expect(shown()).toEqual(['item-a', 'item-b', 'item-c'])
  expect(rowWith('item-a').textContent).toContain('1')
})

it('keeps a row that shrank under a size filter', () => {
  show([A, B, C])
  act(() => model.table.setColumnFilters([{ id: 'size', value: 20 }]))
  show([{ ...A, size: 1 }, B, C])

  expect(shown()).toEqual(['item-a', 'item-b'])
})

it('makes a row active again when it comes back, and puts a new row last', () => {
  show([A, B])
  show([B])
  show([A, B, { id: 'item-new', size: 5 }])

  expectLive(rowWith('item-a'))
  expect(shown()).toEqual(['item-a', 'item-b', 'item-new'])
})

it('drops the gone rows on a new sort', () => {
  show([A, B, C])
  show([B, C])
  act(() => model.table.setSorting([{ id: 'size', desc: false }]))

  expect(shown()).toEqual(['item-c', 'item-b'])
})

it('drops the gone rows on a new filter', () => {
  show([A, B, C])
  show([B, C])
  act(() => model.table.setGlobalFilter('item'))

  expect(shown()).toEqual(['item-b', 'item-c'])
})

it('drops the gone rows when the key changes, as a new scan does, and keeps none without a key', () => {
  show([A, B, C])
  show([B, C])
  show([B, C], '1')
  expect(shown()).toEqual(['item-b', 'item-c'])

  show([B, C], null)
  show([C], null)
  expect(shown()).toEqual(['item-c'])
})

it('drops the gone rows when the view closes', () => {
  show([A, B, C])
  show([B, C])
  act(() => root.render(null))
  show([B, C])

  expect(shown()).toEqual(['item-b', 'item-c'])
})
