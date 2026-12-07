/** The part of a column that decides when it hides. */
export interface Hideable {
  id: string
  /** The width of the column in pixels. */
  size: number
  /** A higher number hides first. A column without a priority never hides. */
  priority?: number
}

/**
 * The column visibility for a container width: while the sizes of the shown columns do not fit,
 * hide the column with the highest priority. Only hidden columns get a key (`false`).
 */
export function visibleColumns(columns: readonly Hideable[], width: number) {
  let total = columns.reduce((sum, column) => sum + column.size, 0)
  const visibility: Record<string, boolean> = {}
  const hideable = columns
    .filter((column) => column.priority !== undefined)
    .toSorted((a, b) => (b.priority ?? 0) - (a.priority ?? 0))
  for (const column of hideable) {
    if (total <= width) {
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
