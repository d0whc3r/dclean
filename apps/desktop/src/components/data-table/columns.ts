import type { Column, RowData } from '@tanstack/react-table'

import type { WidthStep } from '@/lib/width-step'

import type { Features } from './features'

/** The part of a column that decides when it hides. */
export interface Hideable {
  id: string
  /** The width of the column in pixels. */
  size: number
  /** A higher number hides first. A column without a priority never hides. */
  priority?: number
}

/**
 * The column visibility for a container width and the width step of the app. At the narrow step
 * every column with a priority hides, and the table shows cards. At the other steps, while the
 * sizes of the shown columns do not fit, the column with the highest priority hides. Only hidden
 * columns get a key (`false`).
 */
export function visibleColumns(columns: readonly Hideable[], width: number, step: WidthStep) {
  let total = columns.reduce((sum, column) => sum + column.size, 0)
  const visibility: Record<string, boolean> = {}
  const hideable = columns
    .filter((column) => column.priority !== undefined)
    .toSorted((a, b) => (b.priority ?? 0) - (a.priority ?? 0))
  for (const column of hideable) {
    if (step !== 'narrow' && total <= width) {
      break
    }
    visibility[column.id] = false
    total -= column.size
  }
  return visibility
}

/** The size of a column: the saved size, or else its default, inside its limits. */
export function columnSize(
  column: { size: number; minSize?: number; maxSize?: number },
  saved?: number,
): number {
  const size = saved ?? column.size
  return Math.min(Math.max(size, column.minSize ?? 0), column.maxSize ?? Number.POSITIVE_INFINITY)
}

/**
 * The CSS grid tracks of the shown columns: the size of each in pixels, and a `grow` column takes
 * the free width. When no shown column grows, because the one that grows is hidden, the widest does.
 */
export function gridTracks(columns: readonly { id: string; size: number; grow?: boolean }[]) {
  const grows = columns.some((column) => column.grow === true)
  const widest = grows ? '' : columns.toSorted((a, b) => b.size - a.size)[0]?.id
  return columns
    .map((column) =>
      column.grow === true || column.id === widest
        ? `minmax(${column.size}px,1fr)`
        : `${column.size}px`,
    )
    .join(' ')
}

/** The `aria-sort` of a column header: set only on the first sorted column. */
export function ariaSort<T extends RowData>(column: Column<Features, T>) {
  const sorted = column.getIsSorted()
  return sorted !== false && column.getSortIndex() === 0 ? (`${sorted}ending` as const) : undefined
}
