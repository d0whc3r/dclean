import type { Row, RowData } from '@tanstack/react-table'
import { useVirtualizer, type VirtualItem } from '@tanstack/react-virtual'
import type { ReactNode } from 'react'

import { ariaSort, gridTracks } from './columns'
import { DataRow } from './DataRow'
import type { Features } from './features'
import { useFillHeight } from './fill-height'
import { HeaderCell, SortButton } from './HeaderCell'
import { NoRows } from './NoRows'
import type { DataTableModel } from './useDataTable'

/** The header row of a group, across every column. */
const GROUP_ROW =
  'absolute inset-x-0 top-0 flex min-w-0 items-center gap-3 border-b bg-muted/40 px-3 py-2 hover:bg-muted/70'

interface DataTableProps<T extends RowData> {
  /** The accessible name of the table. */
  label: string
  model: DataTableModel<T>
  /** The first guess of the row height in pixels; each row is measured after it renders. */
  rowHeight: number
  /** The id of the current row, which gets `aria-current`. */
  current?: string | null
  /** The content of the header row of a group, when the table groups its rows. */
  renderGroup?: (row: Row<Features, T>) => ReactNode
}

/** The header row of a group, across every column, with what the caller shows in it. */
function GroupRow({
  measureRef,
  item: { index, start },
  expanded,
  children,
}: {
  measureRef: (node: HTMLDivElement | null) => void
  item: VirtualItem
  expanded: boolean
  children: ReactNode
}) {
  return (
    <div
      ref={measureRef}
      data-index={index}
      role="row"
      aria-rowindex={index + 2}
      aria-expanded={expanded}
      className={GROUP_ROW}
      style={{ transform: `translateY(${start}px)` }}
    >
      {children}
    </div>
  )
}

/** The headers of the columns that the width hides, on a second line, in the order of `FoldedCells`. */
function FoldedHeaders<T extends RowData>({ model }: { model: DataTableModel<T> }) {
  'use no memo'
  const columns = model.table
    .getAllLeafColumns()
    .filter((column) => model.narrow[column.id] === false)
  if (columns.length === 0) {
    return null
  }
  return (
    <div
      role="presentation"
      className="col-span-full flex flex-wrap items-center gap-x-4 gap-y-1 px-3 pt-1"
    >
      {columns.map((column) => {
        const label = column.columnDef.meta?.label ?? column.id
        return (
          // A folded column that cannot sort has nothing to click, and its cells name it on each
          // row, so only screen readers get its header.
          <span
            key={column.id}
            role="columnheader"
            aria-sort={ariaSort(column)}
            className={column.getCanSort() ? undefined : 'sr-only'}
          >
            {column.getCanSort() ? <SortButton column={column}>{label}</SortButton> : label}
          </span>
        )
      })}
    </div>
  )
}

/**
 * The view of a `useDataTable` table on TanStack Virtual: only the rows in view are in the DOM.
 * The column sizes become the grid tracks; a `grow` column takes the free width. The columns that
 * the width hides show on a second line of each row, and at the narrow step each row is a card.
 */
export function DataTable<T extends RowData>({
  label,
  model,
  rowHeight,
  current,
  renderGroup,
}: DataTableProps<T>) {
  // The table and the virtualizer change in place, so React Compiler memoization would keep stale rows.
  'use no memo'
  const { table, scrollRef, scrollElement, cards } = model
  const shown = table.getRowModel().rows
  useFillHeight(scrollElement)
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: shown.length,
    getScrollElement: scrollElement,
    estimateSize: () => rowHeight,
    getItemKey: (index) => shown[index]?.id ?? index,
    overscan: 8,
  })
  const headers = table.getHeaderGroups()[0]?.headers ?? []
  const tracks = gridTracks(
    headers.map((header) => ({
      id: header.id,
      size: header.getSize(),
      grow: header.column.columnDef.meta?.grow,
    })),
  )

  return (
    <div
      role="table"
      aria-label={label}
      aria-rowcount={shown.length + 1}
      data-layout={cards ? 'cards' : 'rows'}
      style={{ ['--tracks' as string]: tracks }}
    >
      {/* The columns hide to fit and each cell clips, so the table scrolls down only. */}
      <div ref={scrollRef} role="presentation" className="overflow-x-hidden overflow-y-auto">
        <div role="rowgroup" className="sticky top-0 z-20 bg-card">
          <div
            role="row"
            aria-rowindex={1}
            className="grid grid-cols-(--tracks) items-center border-b py-2 text-xs font-medium text-muted-foreground"
          >
            {headers.map((header) => (
              <HeaderCell key={header.id} header={header} />
            ))}
            <FoldedHeaders model={model} />
          </div>
        </div>
        {shown.length === 0 && <NoRows model={model} />}
        <div role="rowgroup" className="relative" style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map((item) => {
            const row = shown[item.index]
            if (row === undefined) {
              return null
            }
            if (row.getIsGrouped() && renderGroup !== undefined) {
              return (
                <GroupRow
                  key={row.id}
                  measureRef={virtualizer.measureElement}
                  item={item}
                  expanded={row.getIsExpanded()}
                >
                  {renderGroup(row)}
                </GroupRow>
              )
            }
            return (
              <DataRow
                key={row.id}
                row={row}
                item={item}
                model={model}
                current={row.id === current}
                measureRef={virtualizer.measureElement}
              />
            )
          })}
        </div>
      </div>
    </div>
  )
}
