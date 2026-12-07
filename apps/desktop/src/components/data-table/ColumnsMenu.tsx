import { Button, buttonVariants } from '@dclean/ui/components/button'
import { Checkbox } from '@dclean/ui/components/checkbox'
import {
  Popover,
  PopoverContent,
  PopoverTitle,
  PopoverTrigger,
} from '@dclean/ui/components/popover'
import type { Column, RowData } from '@tanstack/react-table'
import { ArrowDown, ArrowUp, Columns3 } from 'lucide-react'

import type { Features } from './features'
import type { DataTableModel } from './useDataTable'

/** The ids of `ids` with the item at `index` moved one place by `by` (-1 or 1). */
function moved(ids: string[], index: number, by: number): string[] {
  const next = [...ids]
  const [id] = next.splice(index, 1)
  if (id !== undefined) {
    next.splice(index + by, 0, id)
  }
  return next
}

function ColumnItem<T extends RowData>({
  column,
  narrow,
  onMove,
  first,
  last,
}: {
  column: Column<Features, T>
  narrow: boolean
  onMove: (by: number) => void
  first: boolean
  last: boolean
}) {
  'use no memo'
  const label = column.columnDef.meta?.label ?? column.id
  const pinned = column.getIsPinned() !== false
  return (
    <li className="flex items-center gap-2">
      <label className="flex flex-1 items-center gap-2">
        <Checkbox
          // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
          checked={column.getIsVisible() || narrow}
          disabled={!column.getCanHide()}
          onCheckedChange={(checked) => column.toggleVisibility(checked)}
        />
        {label}
        {narrow && <span className="text-xs text-muted-foreground">(no room)</span>}
      </label>
      {!pinned && (
        <>
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={`Move ${label} earlier`}
            disabled={first}
            onClick={() => onMove(-1)}
          >
            <ArrowUp aria-hidden="true" />
          </Button>
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={`Move ${label} later`}
            disabled={last}
            onClick={() => onMove(1)}
          >
            <ArrowDown aria-hidden="true" />
          </Button>
        </>
      )}
    </li>
  )
}

/** The menu that shows, hides, and moves the columns of a table, and resets its layout. */
export function ColumnsMenu<T extends RowData>({ model }: { model: DataTableModel<T> }) {
  'use no memo'
  const { table, narrow } = model
  const columns = table.getAllLeafColumns()
  const movable = columns.filter((column) => column.getIsPinned() === false)
  const ids = movable.map((column) => column.id)

  function reset() {
    table.resetSorting()
    table.resetColumnSizing(true)
    table.resetColumnVisibility(true)
    table.resetColumnOrder(true)
  }

  return (
    <Popover>
      <PopoverTrigger className={buttonVariants({ variant: 'outline', size: 'sm' })}>
        <Columns3 aria-hidden="true" />
        Columns
      </PopoverTrigger>
      <PopoverContent className="grid gap-3">
        <PopoverTitle>Columns</PopoverTitle>
        <ul className="m-0 grid list-none gap-1 p-0">
          {columns.map((column) => {
            const index = ids.indexOf(column.id)
            return (
              <ColumnItem
                key={column.id}
                column={column}
                narrow={narrow[column.id] === false}
                first={index <= 0}
                last={index === ids.length - 1}
                onMove={(by) => table.setColumnOrder(moved(ids, index, by))}
              />
            )
          })}
        </ul>
        <Button variant="ghost" size="sm" onClick={reset} className="justify-self-start">
          Reset the columns
        </Button>
      </PopoverContent>
    </Popover>
  )
}
