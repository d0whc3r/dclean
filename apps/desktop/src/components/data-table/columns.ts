import type { ReactNode } from 'react'

/** The part of a column that decides when it hides. */
export interface Hideable {
  id: string
  /** The narrowest width in pixels at which the column is still useful. */
  minWidth: number
  /** A higher number hides first. A column without a priority never hides. */
  priority?: number
}

/** One column of a DataTable. */
export interface DataColumn<T> extends Hideable {
  /** The header text. Use a visually hidden span for a column without a visible header. */
  header: ReactNode
  cell: (row: T) => ReactNode
  /** The CSS grid track of the column, such as `7rem` or `minmax(0,1fr)`. */
  width: string
  /** The classes of the header and of each cell. */
  className?: string
  /** The number to sort by. A column with it gets a sort button in its header. */
  sortValue?: (row: T) => number
}

/**
 * The column visibility for a container width: while the minimum widths of the shown columns do
 * not fit, hide the column with the highest priority. Only hidden columns get a key (`false`).
 */
export function visibleColumns(columns: readonly Hideable[], width: number) {
  let total = columns.reduce((sum, column) => sum + column.minWidth, 0)
  const visibility: Record<string, boolean> = {}
  const hideable = columns
    .filter((column) => column.priority !== undefined)
    .toSorted((a, b) => (b.priority ?? 0) - (a.priority ?? 0))
  for (const column of hideable) {
    if (total <= width) {
      break
    }
    visibility[column.id] = false
    total -= column.minWidth
  }
  return visibility
}
