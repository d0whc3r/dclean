import { cn } from '@dclean/ui/lib/utils'
import { FlexRender, type Row, type RowData } from '@tanstack/react-table'
import type { VirtualItem } from '@tanstack/react-virtual'

import type { Features } from './features'
import { GONE_CELL, GoneNote, GonePath } from './GoneNote'
import type { DataTableModel } from './useDataTable'

const ROW =
  'group/row absolute inset-x-0 top-0 grid grid-cols-(--tracks) items-center border-b py-2 hover:bg-muted/50 data-[selected=true]:bg-info/15 aria-[current=true]:outline aria-[current=true]:outline-1 aria-[current=true]:outline-offset-[-1px] aria-[current=true]:outline-info'

/** A row as a card: the card is drawn behind the cells, so the virtual rows keep no gap to measure. */
const CARD =
  'border-b-0 py-3 before:pointer-events-none before:absolute before:inset-x-2 before:inset-y-1 before:-z-10 before:rounded-lg before:border before:border-border before:bg-card hover:bg-transparent hover:before:bg-muted/50 data-[selected=true]:bg-transparent data-[selected=true]:before:bg-info/15 aria-[current=true]:outline-none aria-[current=true]:before:border-info'

/** The values of the columns that the width hides, on a second line of the row with their names. */
function FoldedCells<T extends RowData>({
  row,
  gone,
  narrow,
}: {
  row: Row<Features, T>
  gone: boolean
  narrow: Partial<Record<string, boolean>>
}) {
  'use no memo'
  const cells = row
    .getAllCells()
    .filter(
      (cell) => narrow[cell.column.id] === false && cell.column.columnDef.meta?.floats !== true,
    )
  if (cells.length === 0) {
    return null
  }
  return (
    <div
      inert={gone}
      className={cn(
        'col-span-full flex min-w-0 flex-wrap items-center gap-x-4 gap-y-1 px-3 pt-1 text-xs',
        gone && GONE_CELL,
      )}
    >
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

/** The folded value that floats over the end of the `grow` column, which is in the grid column `at`. */
function FloatingCell<T extends RowData>({
  row,
  at,
  narrow,
}: {
  row: Row<Features, T>
  at: number
  narrow: Partial<Record<string, boolean>>
}) {
  'use no memo'
  const cell = row
    .getAllCells()
    .find(({ column }) => narrow[column.id] === false && column.columnDef.meta?.floats === true)
  return (
    cell !== undefined && (
      <span
        role="cell"
        className="z-10 row-start-1 me-3 max-w-[calc(100%-1.5rem)] justify-self-end rounded-md border bg-card px-2 py-0.5 text-xs empty:hidden"
        style={{ gridColumn: at }}
      >
        <FlexRender cell={cell} />
      </span>
    )
  )
}

/** A row of the table. A gone row keeps its place and its height, and nothing in it acts. */
export function DataRow<T extends RowData>({
  row,
  item,
  model,
  current,
  measureRef,
}: {
  row: Row<Features, T>
  item: VirtualItem
  model: DataTableModel<T>
  current: boolean
  measureRef: (node: HTMLDivElement | null) => void
}) {
  'use no memo'
  const { kept, goneNote, narrow, cards } = model
  const gone = kept.gone.has(row.id)
  const cells = row.getVisibleCells()
  const grow = cells.findIndex((cell) => cell.column.columnDef.meta?.grow === true)
  return (
    <div
      ref={measureRef}
      data-index={item.index}
      aria-disabled={gone || undefined}
      data-selected={row.getIsSelected() && !gone}
      role="row"
      aria-rowindex={item.index + 2}
      aria-current={current ? 'true' : undefined}
      className={cn(ROW, cards && CARD)}
      style={{ transform: `translateY(${item.start}px)` }}
    >
      {cells.map((cell, index) => (
        <span
          key={cell.id}
          role="cell"
          inert={gone}
          // An explicit place, so the floating cell can share the one of the `grow` column.
          style={{ gridColumn: index + 1, gridRow: 1 }}
          // A cell clips what is wider than its column, so it never covers the next one;
          // the margin keeps the focus ring of a control in view.
          className={cn(
            'min-w-0 overflow-clip px-3 [overflow-clip-margin:4px]',
            cell.column.columnDef.meta?.className,
            gone && GONE_CELL,
          )}
        >
          {/* The note of a gone row already says what its job did. */}
          {gone && cell.column.columnDef.meta?.floats === true ? null : <FlexRender cell={cell} />}
        </span>
      ))}
      {!gone && (
        <FloatingCell row={row} at={grow === -1 ? cells.length : grow + 1} narrow={narrow} />
      )}
      <FoldedCells row={row} gone={gone} narrow={narrow} />
      {gone &&
        (goneNote === undefined ? (
          <GonePath path={row.id} />
        ) : (
          <GoneNote>{goneNote(row.original)}</GoneNote>
        ))}
    </div>
  )
}
