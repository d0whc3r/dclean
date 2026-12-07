import { cn } from '@dclean/ui/lib/utils'
import { FlexRender, type Header, type RowData } from '@tanstack/react-table'
import { ArrowDown, ArrowUp } from 'lucide-react'
import type { KeyboardEvent } from 'react'

import type { Features } from './features'

/** The width change of one arrow key press on a resize handle, in pixels. */
const STEP = 16
const BIG_STEP = 64

/** The sort button of a header. Shift with a click or Enter adds the column to the sort. */
function SortButton<T extends RowData>({ header }: { header: Header<Features, T> }) {
  'use no memo'
  const { column } = header
  const sorted = column.getIsSorted()
  const index = column.getSortIndex()
  const Arrow = sorted === 'asc' ? ArrowUp : ArrowDown
  return (
    <button
      type="button"
      onClick={column.getToggleSortingHandler()}
      title="Sort. Shift adds this column to the sort."
      className="inline-flex cursor-pointer items-center gap-1 hover:text-foreground"
    >
      <FlexRender header={header} />
      <Arrow aria-hidden="true" className={cn('size-3', sorted === false && 'opacity-0')} />
      {index > 0 && (
        <span className="measured text-[0.65rem]">
          <span className="sr-only">, sort level </span>
          {index + 1}
        </span>
      )}
    </button>
  )
}

/** The handle on the end edge of a header: drag it, press the arrow keys, or double-click to reset. */
function ResizeHandle<T extends RowData>({ header }: { header: Header<Features, T> }) {
  'use no memo'
  const { column } = header
  const size = column.getSize()
  const handler = header.getResizeHandler()
  function onKeyDown(event: KeyboardEvent) {
    const step = event.shiftKey ? BIG_STEP : STEP
    const delta = { ArrowLeft: -step, ArrowRight: step }[event.key]
    if (delta !== undefined) {
      event.preventDefault()
      header.getContext().table.setColumnSizing((prev) => ({ ...prev, [column.id]: size + delta }))
    } else if (event.key === 'Home' || event.key === 'Enter') {
      event.preventDefault()
      column.resetSize()
    }
  }
  return (
    <div
      role="separator"
      tabIndex={0}
      aria-orientation="vertical"
      aria-label={`Resize the ${column.columnDef.meta?.label ?? column.id} column`}
      aria-valuenow={size}
      aria-valuemin={column.columnDef.minSize ?? 0}
      aria-valuemax={column.columnDef.maxSize ?? size}
      onMouseDown={handler}
      onTouchStart={handler}
      onDoubleClick={() => column.resetSize()}
      onKeyDown={onKeyDown}
      className={cn(
        'absolute inset-y-0 end-0 z-10 w-2 cursor-col-resize touch-none select-none after:absolute after:inset-y-1 after:end-0.5 after:w-px after:bg-border hover:after:bg-foreground focus-visible:outline-2 focus-visible:outline-ring',
        column.getIsResizing() && 'after:bg-info',
      )}
    />
  )
}

/** A column header: the sort button or the label, `aria-sort` on the first sorted column, and the resize handle. */
export function HeaderCell<T extends RowData>({ header }: { header: Header<Features, T> }) {
  'use no memo'
  const { column } = header
  const sorted = column.getIsSorted()
  const primary = sorted !== false && column.getSortIndex() === 0
  return (
    <span
      role="columnheader"
      aria-sort={primary ? `${sorted}ending` : undefined}
      className={cn('relative px-3', column.columnDef.meta?.className)}
    >
      {column.getCanSort() ? <SortButton header={header} /> : <FlexRender header={header} />}
      {column.getCanResize() && <ResizeHandle header={header} />}
    </span>
  )
}
