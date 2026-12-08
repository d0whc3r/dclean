import { cn } from '@dclean/ui/lib/utils'
import { FlexRender, type RowData } from '@tanstack/react-table'
import { useVirtualizer } from '@tanstack/react-virtual'

import { useFillHeight } from './fill-height'
import { HeaderCell } from './HeaderCell'
import type { DataTableModel } from './useDataTable'

const ROW =
  'absolute inset-x-0 top-0 grid grid-cols-(--tracks) items-center border-b py-2 hover:bg-muted/50 data-[selected=true]:bg-info/15 aria-[current=true]:outline aria-[current=true]:outline-1 aria-[current=true]:outline-offset-[-1px] aria-[current=true]:outline-info'

interface DataTableProps<T extends RowData> {
  /** The accessible name of the table. */
  label: string
  model: DataTableModel<T>
  /** The first guess of the row height in pixels; each row is measured after it renders. */
  rowHeight: number
  /** The id of the current row, which gets `aria-current`. */
  current?: string | null
}

/**
 * The view of a `useDataTable` table on TanStack Virtual: only the rows in view are in the DOM.
 * The column sizes become the grid tracks; a `grow` column takes the free width.
 */
export function DataTable<T extends RowData>({
  label,
  model,
  rowHeight,
  current,
}: DataTableProps<T>) {
  // The table and the virtualizer change in place, so React Compiler memoization would keep stale rows.
  'use no memo'
  const { table, scrollRef, scrollElement } = model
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
  const tracks = headers
    .map((header) =>
      header.column.columnDef.meta?.grow === true
        ? `minmax(${header.getSize()}px,1fr)`
        : `${header.getSize()}px`,
    )
    .join(' ')

  return (
    <div
      role="table"
      aria-label={label}
      aria-rowcount={shown.length + 1}
      style={{ ['--tracks' as string]: tracks }}
    >
      <div ref={scrollRef} role="presentation" className="overflow-auto">
        <div role="rowgroup" className="sticky top-0 z-20 bg-card">
          <div
            role="row"
            aria-rowindex={1}
            className="grid grid-cols-(--tracks) items-center border-b py-2 text-xs font-medium text-muted-foreground"
          >
            {headers.map((header) => (
              <HeaderCell key={header.id} header={header} />
            ))}
          </div>
        </div>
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
                data-selected={row.getIsSelected()}
                role="row"
                aria-rowindex={item.index + 2}
                aria-current={row.id === current ? 'true' : undefined}
                className={ROW}
                style={{ transform: `translateY(${item.start}px)` }}
              >
                {row.getVisibleCells().map((cell) => (
                  <span
                    key={cell.id}
                    role="cell"
                    className={cn('min-w-0 px-3', cell.column.columnDef.meta?.className)}
                  >
                    <FlexRender cell={cell} />
                  </span>
                ))}
              </div>
            )
          })}
        </div>
      </div>
    </div>
  )
}
