import { cn } from '@dclean/ui/lib/utils'
import { FlexRender, type Row, type RowData } from '@tanstack/react-table'
import { useVirtualizer, type VirtualItem } from '@tanstack/react-virtual'
import type { ReactNode } from 'react'

import { ariaSort, gridTracks } from './columns'
import type { Features } from './features'
import { useFillHeight } from './fill-height'
import { HeaderCell, SortButton } from './HeaderCell'
import { NoRows } from './NoRows'
import type { DataTableModel } from './useDataTable'

const ROW =
  'group/row absolute inset-x-0 top-0 grid grid-cols-(--tracks) items-center border-b py-2 hover:bg-muted/50 data-[selected=true]:bg-info/15 aria-[current=true]:outline aria-[current=true]:outline-1 aria-[current=true]:outline-offset-[-1px] aria-[current=true]:outline-info'

/** The header row of a group, across every column. */
const GROUP_ROW =
  'absolute inset-x-0 top-0 flex min-w-0 items-center gap-3 border-b bg-muted/40 px-3 py-2 hover:bg-muted/70'

/** A row as a card: the card is drawn behind the cells, so the virtual rows keep no gap to measure. */
const CARD =
  'border-b-0 py-3 before:pointer-events-none before:absolute before:inset-x-2 before:inset-y-1 before:-z-10 before:rounded-lg before:border before:border-border before:bg-card hover:bg-transparent hover:before:bg-muted/50 data-[selected=true]:bg-transparent data-[selected=true]:before:bg-info/15 aria-[current=true]:outline-none aria-[current=true]:before:border-info'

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

/** The values of the columns that the width hides, on a second line of the row with their names. */
function FoldedCells<T extends RowData>({
  row,
  narrow,
}: {
  row: Row<Features, T>
  narrow: Partial<Record<string, boolean>>
}) {
  'use no memo'
  const cells = row.getAllCells().filter((cell) => narrow[cell.column.id] === false)
  if (cells.length === 0) {
    return null
  }
  return (
    <div className="col-span-full flex min-w-0 flex-wrap items-center gap-x-4 gap-y-1 px-3 pt-1 text-xs">
      {cells.map((cell) => (
        <span
          key={cell.id}
          role="cell"
          // A cell without a value, such as the status of a row with no job, shows no name either.
          className="inline-flex max-w-full min-w-0 items-center gap-1.5 has-[>span:last-child:empty]:hidden"
        >
          <span className="shrink-0 text-muted-foreground">
            {cell.column.columnDef.meta?.label ?? cell.column.id}
          </span>
          <span className="min-w-0">
            <FlexRender cell={cell} />
          </span>
        </span>
      ))}
    </div>
  )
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
  const { table, scrollRef, scrollElement, narrow, cards } = model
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
              <div
                key={row.id}
                ref={virtualizer.measureElement}
                data-index={item.index}
                data-selected={row.getIsSelected()}
                role="row"
                aria-rowindex={item.index + 2}
                aria-current={row.id === current ? 'true' : undefined}
                className={cn(ROW, cards && CARD)}
                style={{ transform: `translateY(${item.start}px)` }}
              >
                {row.getVisibleCells().map((cell) => (
                  <span
                    key={cell.id}
                    role="cell"
                    // A cell clips what is wider than its column, so it never covers the next one;
                    // the margin keeps the focus ring of a control in view.
                    className={cn(
                      'min-w-0 overflow-clip px-3 [overflow-clip-margin:4px]',
                      cell.column.columnDef.meta?.className,
                    )}
                  >
                    <FlexRender cell={cell} />
                  </span>
                ))}
                <FoldedCells row={row} narrow={narrow} />
              </div>
            )
          })}
        </div>
      </div>
    </div>
  )
}
