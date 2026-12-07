import { cn } from '@dclean/ui/lib/utils'
import {
  columnVisibilityFeature,
  createSortedRowModel,
  rowSortingFeature,
  tableFeatures,
  useTable,
  type Column,
  type ColumnDef,
  type RowData,
  type SortingState,
} from '@tanstack/react-table'
import { useVirtualizer } from '@tanstack/react-virtual'
import { ArrowDown, ArrowUp } from 'lucide-react'
import { type RefObject, useLayoutEffect, useRef, useState } from 'react'

import { visibleColumns, type DataColumn } from './columns'

const features = tableFeatures({
  columnVisibilityFeature,
  rowSortingFeature,
  sortedRowModel: createSortedRowModel(),
})
type Features = typeof features

const CELL = 'px-3'
const ROW =
  'absolute inset-x-0 top-0 grid items-center border-b py-2 hover:bg-muted/50 aria-[current=true]:outline aria-[current=true]:outline-1 aria-[current=true]:outline-offset-[-1px] aria-[current=true]:outline-info'

interface DataTableProps<T extends RowData> {
  /** The accessible name of the table. */
  label: string
  rows: T[]
  columns: DataColumn<T>[]
  getRowId: (row: T) => string
  /** The first guess of the row height in pixels; each row is measured after it renders. */
  rowHeight: number
  /** The sort when the table opens, such as `[{ id: 'size', desc: true }]`. */
  initialSort?: SortingState
  /** The id of the current row, which gets `aria-current`. */
  current?: string | null
  rowClassName?: (row: T) => string | false | undefined
}

/** The container width in pixels, measured before the first paint and on each resize. */
function useWidth(ref: RefObject<HTMLElement | null>) {
  const [width, setWidth] = useState(Number.POSITIVE_INFINITY)
  useLayoutEffect(() => {
    const element = ref.current
    if (element === null) {
      return
    }
    setWidth(element.clientWidth)
    const observer = new ResizeObserver(([entry]) => {
      if (entry !== undefined) {
        setWidth(entry.contentRect.width)
      }
    })
    observer.observe(element)
    return () => observer.disconnect()
  }, [ref])
  return width
}

/** The sort button of a header. `sorted` is a prop, because `column` keeps its identity when it sorts. */
function SortHeader<T extends RowData>({
  column,
  header,
  sorted,
}: {
  column: Column<Features, T>
  header: DataColumn<T>
  sorted: false | 'asc' | 'desc'
}) {
  const Arrow = sorted === 'asc' ? ArrowUp : ArrowDown
  return (
    <button
      type="button"
      onClick={column.getToggleSortingHandler()}
      className="inline-flex cursor-pointer items-center gap-1 hover:text-foreground"
    >
      {header.header}
      <Arrow aria-hidden="true" className={cn('size-3', sorted === false && 'opacity-0')} />
    </button>
  )
}

/** The header row: a sort button for each sortable column, and `aria-sort` on the sorted one. */
function HeaderRow<T extends RowData>(props: {
  leaves: Column<Features, T>[]
  byId: Map<string, DataColumn<T>>
  tracks: string
}) {
  // The columns change in place when the table sorts, so React Compiler memoization would keep a stale sort.
  'use no memo'
  return (
    <div role="rowgroup" className="sticky top-0 z-20 bg-card">
      <div
        role="row"
        aria-rowindex={1}
        className="grid items-center border-b py-2 text-xs font-medium text-muted-foreground"
        style={{ gridTemplateColumns: props.tracks }}
      >
        {props.leaves.map((column) => {
          const spec = props.byId.get(column.id)
          const sorted = column.getIsSorted()
          return (
            <span
              key={column.id}
              role="columnheader"
              aria-sort={sorted === false ? undefined : `${sorted}ending`}
              className={cn(CELL, spec?.className)}
            >
              {spec !== undefined && column.getCanSort() ? (
                <SortHeader column={column} header={spec} sorted={sorted} />
              ) : (
                spec?.header
              )}
            </span>
          )
        })}
      </div>
    </div>
  )
}

function toDefs<T extends RowData>(columns: DataColumn<T>[]): ColumnDef<Features, T>[] {
  return columns.map((column) => ({
    id: column.id,
    ...(column.sortValue === undefined
      ? { enableSorting: false }
      : { accessorFn: column.sortValue, sortDescFirst: true }),
  }))
}

/**
 * The TanStack column definitions. They hold only the ids and the sort values, and they change
 * only when those change, so the table does not sort again on each render. The cells come from
 * the latest `columns`.
 */
function useColumnDefs<T extends RowData>(columns: DataColumn<T>[]) {
  const key = columns
    .map((column) => `${column.id}:${String(column.sortValue !== undefined)}`)
    .join()
  const [cache, setCache] = useState(() => ({ key, defs: toDefs(columns) }))
  if (cache.key === key) {
    return cache.defs
  }
  const next = { key, defs: toDefs(columns) }
  setCache(next)
  return next.defs
}

/**
 * A table on TanStack Table and TanStack Virtual: only the rows in view are in the DOM, a column
 * with a `sortValue` sorts from its header, and columns with a `priority` hide when the container
 * is too narrow for them.
 */
export function DataTable<T extends RowData>(props: DataTableProps<T>) {
  // The table and the virtualizer change in place, so React Compiler memoization would keep stale rows.
  'use no memo'
  const { label, rows, columns, getRowId, rowHeight, initialSort = [], current } = props
  const scrollRef = useRef<HTMLDivElement>(null)
  const width = useWidth(scrollRef)
  const [sorting, setSorting] = useState(initialSort)
  const byId = new Map(columns.map((column) => [column.id, column]))
  const defs = useColumnDefs(columns)
  const table = useTable({
    features,
    columns: defs,
    data: rows,
    getRowId: (row) => getRowId(row),
    state: { sorting, columnVisibility: visibleColumns(columns, width) },
    onSortingChange: setSorting,
  })
  const shown = table.getRowModel().rows
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: shown.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => rowHeight,
    getItemKey: (index) => shown[index]?.id ?? index,
    overscan: 8,
  })
  const leaves = table.getVisibleLeafColumns()
  const tracks = leaves.map((column) => byId.get(column.id)?.width ?? 'auto').join(' ')

  return (
    <div role="table" aria-label={label} aria-rowcount={shown.length + 1}>
      <div ref={scrollRef} role="presentation" className="max-h-[calc(100dvh-16rem)] overflow-auto">
        <HeaderRow leaves={leaves} byId={byId} tracks={tracks} />
        <div role="rowgroup" className="relative" style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map((item) => {
            const row = shown[item.index]
            if (row === undefined) {
              return null
            }
            return (
              <div
                key={row.id}
                ref={virtualizer.measureElement}
                data-index={item.index}
                role="row"
                aria-rowindex={item.index + 2}
                aria-current={row.id === current ? 'true' : undefined}
                className={cn(ROW, props.rowClassName?.(row.original))}
                style={{ gridTemplateColumns: tracks, transform: `translateY(${item.start}px)` }}
              >
                {row.getVisibleCells().map((cell) => {
                  const spec = byId.get(cell.column.id)
                  return (
                    <span
                      key={cell.id}
                      role="cell"
                      className={cn(CELL, 'min-w-0', spec?.className)}
                    >
                      {spec?.cell(row.original)}
                    </span>
                  )
                })}
              </div>
            )
          })}
        </div>
      </div>
    </div>
  )
}
