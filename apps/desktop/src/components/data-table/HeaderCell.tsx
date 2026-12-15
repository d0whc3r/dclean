import { cn } from '@dclean/ui/lib/utils'
import { FlexRender, type Column, type Header, type RowData } from '@tanstack/react-table'
import { ArrowDown, ArrowUp } from 'lucide-react'
import type { KeyboardEvent, ReactNode } from 'react'

import { ariaSort } from './columns'
import type { Features } from './features'

/** The width change of one arrow key press on a resize handle, in pixels. */
const STEP = 16
const BIG_STEP = 64

/** The sort button of a column. Shift with a click or Enter adds the column to the sort. */
export function SortButton<T extends RowData>({
  column,
  children,
}: {
  column: Column<Features, T>
  children: ReactNode
}) {
  'use no memo'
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
      {children}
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
    // oxlint-disable jsx-a11y/no-noninteractive-tabindex -- A movable ARIA separator needs keyboard focus.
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
    // oxlint-enable jsx-a11y/no-noninteractive-tabindex
  )
}

/** A column header: the sort button or the label, `aria-sort` on the first sorted column, and the resize handle. */
export function HeaderCell<T extends RowData>({ header }: { header: Header<Features, T> }) {
  'use no memo'
  const { column } = header
  return (
    <span
      role="columnheader"
      aria-sort={ariaSort(column)}
      className={cn('relative px-3', column.columnDef.meta?.className)}
    >
      {column.getCanSort() ? (
        <SortButton column={column}>
          <FlexRender header={header} />
        </SortButton>
      ) : (
        <FlexRender header={header} />
      )}
      {column.getCanResize() && <ResizeHandle header={header} />}
    </span>
  )
}
