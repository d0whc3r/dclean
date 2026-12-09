import {
  functionalUpdate,
  useTable,
  type ColumnPinningState,
  type ReactTable,
  type RowData,
  type SortingState,
  type TableOptions,
  type Updater,
} from '@tanstack/react-table'
import { useCallback, useEffect, useRef, useState } from 'react'

import { useWidthStep } from '@/lib/width-step'

import { columnSize, visibleColumns } from './columns'
import { features, type DataColumn, type Features } from './features'
import { loadSaved, saveState, type SavedState } from './saved-state'

export type DataTableInstance<T extends RowData> = ReactTable<Features, T>

export interface DataTableOptions<T extends RowData> {
  /** The key of the saved sort, sizes, visibility, and order of the table in localStorage. */
  id: string
  rows: T[]
  columns: DataColumn<T>[]
  getRowId: (row: T) => string
  /** The sort before the user sorts, such as `[{ id: 'size', desc: true }]`. */
  initialSort?: SortingState
  /** The columns that stay at the start or the end; the user does not move them. */
  pinning?: ColumnPinningState
  /** The options that the caller owns, such as the filters and the selection of Cleanup. */
  options?: Partial<TableOptions<Features, T>>
}

export interface DataTableModel<T extends RowData> {
  table: DataTableInstance<T>
  /** The ref of the scroll container: the table measures its width to hide columns. */
  scrollRef: (element: HTMLDivElement | null) => (() => void) | undefined
  scrollElement: () => HTMLDivElement | null
  /** The columns that are hidden because the container is too narrow for them. */
  narrow: Partial<Record<string, boolean>>
  /** The app is at the narrow width step: the table shows one card per row. */
  cards: boolean
}

const NO_PINNING: ColumnPinningState = { start: [], end: [] }

/** The width of the scroll container, measured when it mounts and on each resize. */
export function useWidth() {
  const [width, setWidth] = useState(Number.POSITIVE_INFINITY)
  const element = useRef<HTMLDivElement | null>(null)
  const scrollRef = useCallback((node: HTMLDivElement | null) => {
    element.current = node
    if (node === null) {
      return
    }
    setWidth(node.clientWidth)
    const observer = new ResizeObserver(([entry]) => {
      if (entry !== undefined) {
        setWidth(entry.contentRect.width)
      }
    })
    observer.observe(node)
    return () => observer.disconnect()
  }, [])
  const scrollElement = useCallback(() => element.current, [])
  return { width, scrollRef, scrollElement }
}

/** The sort, sizes, visibility, and order that the user sets, loaded from and saved to localStorage. */
function useSavedState(id: string, initialSort: SortingState) {
  const [saved, setSaved] = useState<SavedState>(() => ({
    sorting: initialSort,
    columnSizing: {},
    columnVisibility: {},
    columnOrder: [],
    ...loadSaved(id),
  }))
  useEffect(() => saveState(id, saved), [id, saved])
  function on<K extends keyof SavedState>(slice: K) {
    return (updater: Updater<SavedState[K]>) =>
      setSaved((prev) => ({ ...prev, [slice]: functionalUpdate(updater, prev[slice]) }))
  }
  return { saved, on }
}

/**
 * A table on the stock TanStack Table features. The user sorts (Shift adds a column), resizes,
 * hides, and moves columns, and the table saves those choices. Columns with a `priority` also
 * hide while the container is too narrow for them.
 */
export function useDataTable<T extends RowData>(props: DataTableOptions<T>): DataTableModel<T> {
  // The table changes in place, so React Compiler memoization would keep stale rows.
  'use no memo'
  const { id, rows, columns, getRowId, initialSort = [], pinning = NO_PINNING, options } = props
  const { width, scrollRef, scrollElement } = useWidth()
  const step = useWidthStep()
  const { saved, on } = useSavedState(id, initialSort)
  const visibility: Partial<Record<string, boolean>> = saved.columnVisibility
  const chosen = columns.filter((column) => visibility[column.id] !== false)
  const narrow = visibleColumns(
    chosen.map((column) => ({
      id: column.id,
      size: columnSize(column, saved.columnSizing[column.id]),
      priority: column.meta.priority,
    })),
    width,
    step,
  )
  const table = useTable({
    features,
    columns,
    data: rows,
    getRowId: (row) => getRowId(row),
    initialState: { sorting: initialSort },
    columnResizeMode: 'onChange',
    globalFilterFn: 'includesString',
    getColumnCanGlobalFilter: (column) =>
      'enableGlobalFilter' in column.columnDef && column.columnDef.enableGlobalFilter === true,
    ...options,
    state: {
      ...saved,
      columnVisibility: { ...saved.columnVisibility, ...narrow },
      columnPinning: pinning,
      ...options?.state,
    },
    onSortingChange: on('sorting'),
    onColumnSizingChange: on('columnSizing'),
    onColumnVisibilityChange: on('columnVisibility'),
    onColumnOrderChange: on('columnOrder'),
  })
  return { table, scrollRef, scrollElement, narrow, cards: step === 'narrow' }
}
