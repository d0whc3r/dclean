import {
  functionalUpdate,
  useTable,
  type ColumnPinningState,
  type ColumnFiltersState,
  type FilterFn,
  type ReactTable,
  type Row,
  type RowData,
  type SortingState,
  type TableOptions,
  type Updater,
} from '@tanstack/react-table'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'

import { useWidthStep } from '@/lib/width-step'

import { columnSize, visibleColumns } from './columns'
import { features, type DataColumn, type Features } from './features'
import { useKeptRows, type KeptRows } from './kept-rows'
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
  /**
   * Keeps the rows in place while the data changes (`useKeptRows`), until this key, the sort, or a
   * filter changes. Without a key the table shows the data as it is.
   */
  keepKey?: string | null
  /** What happened to a row that left the data. By default its id is a path, and `GonePath` says it. */
  goneNote?: (row: T) => string
  /** The options that the caller owns, such as the filters and the selection of Cleanup. */
  options?: Partial<TableOptions<Features, T>>
}

export interface DataTableModel<T extends RowData> {
  table: DataTableInstance<T>
  /** The ref of the scroll container: the table measures its width to hide columns. */
  scrollRef: (element: HTMLDivElement | null) => (() => void) | undefined
  scrollElement: () => HTMLDivElement | null
  /** The rows that left the data and keep their place, by id and as each was first seen. */
  kept: Pick<KeptRows<T>, 'gone' | 'first'>
  goneNote?: (row: T) => string
  /** The columns that are hidden because the container is too narrow for them. */
  narrow: Partial<Record<string, boolean>>
  /** The app is at the narrow width step: the table shows one card per row. */
  cards: boolean
}

const NO_PINNING: ColumnPinningState = { start: [], end: [] }

/** `row` as the user first saw it, for a filter. */
function asFirst<T extends RowData>(
  row: Row<Features, T>,
  first: ReadonlyMap<string, T>,
): Row<Features, T> {
  const original = first.get(row.id)
  if (original === undefined) {
    return row
  }
  // The prototype keeps the methods of the row.
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion -- Object.create returns any
  return Object.create(row, { original: { value: original } }) as Row<Features, T>
}

/** `filter` on each row as the user first saw it. */
function filterFirst<T extends RowData>(
  filter: FilterFn<Features, T>,
  first: ReadonlyMap<string, T>,
): FilterFn<Features, T> {
  return Object.assign(
    ((row, id, value, addMeta) => filter(asFirst(row, first), id, value, addMeta)) satisfies (
      ...args: Parameters<FilterFn<Features, T>>
    ) => boolean,
    filter,
  )
}

/**
 * `columns` that sort and filter by each row as the user first saw it, so a new value moves no row,
 * and whose facets, such as the count of each filter, leave out the gone rows.
 */
function columnsOfFirst<T extends RowData>(
  columns: DataColumn<T>[],
  { gone, first }: Pick<KeptRows<T>, 'gone' | 'first'>,
  getRowId: (row: T) => string,
): DataColumn<T>[] {
  return columns.map((column) => {
    const { filterFn } = column
    const next = {
      ...column,
      ...(typeof filterFn === 'function' && { filterFn: filterFirst(filterFn, first) }),
    }
    if (!('accessorFn' in column) || column.accessorFn === undefined) {
      return next
    }
    const { accessorFn, getUniqueValues } = column
    return {
      ...next,
      accessorFn: (row: T, index: number) => accessorFn(first.get(getRowId(row)) ?? row, index),
      getUniqueValues: (row: T, index: number): readonly unknown[] =>
        gone.has(getRowId(row)) ? [] : (getUniqueValues?.(row, index) ?? [accessorFn(row, index)]),
    }
  })
}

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
  const { keepKey = null, goneNote } = props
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
  const [globalFilter, onGlobalFilterChange] = useState<unknown>('')
  const [columnFilters, onColumnFiltersChange] = useState<ColumnFiltersState>([])
  const filters = { globalFilter, columnFilters, ...options?.state }
  const kept = useKeptRows(
    rows,
    getRowId,
    keepKey === null
      ? null
      : JSON.stringify([
          keepKey,
          saved.sorting,
          filters.globalFilter,
          filters.columnFilters,
          options?.state?.grouping,
        ]),
  )
  const { gone, first } = kept
  const stable = useMemo(
    () => columnsOfFirst(columns, { gone, first }, getRowId),
    // `getRowId` is a new function on each render and always reads the same id.
    // oxlint-disable-next-line react/memo-dependencies, react-hooks/exhaustive-deps
    [columns, gone, first],
  )
  const { enableRowSelection = true, globalFilterFn = 'includesString' } = options ?? {}
  const table = useTable({
    features,
    columns: stable,
    data: kept.rows,
    getRowId: (row) => getRowId(row),
    initialState: { sorting: initialSort },
    columnResizeMode: 'onChange',
    getColumnCanGlobalFilter: (column) =>
      'enableGlobalFilter' in column.columnDef && column.columnDef.enableGlobalFilter === true,
    onGlobalFilterChange,
    onColumnFiltersChange,
    ...options,
    globalFilterFn:
      typeof globalFilterFn === 'function'
        ? filterFirst(globalFilterFn, kept.first)
        : globalFilterFn,
    enableRowSelection: (row) =>
      !kept.gone.has(row.id) &&
      (typeof enableRowSelection === 'function' ? enableRowSelection(row) : enableRowSelection),
    state: {
      ...saved,
      globalFilter,
      columnFilters,
      columnVisibility: { ...saved.columnVisibility, ...narrow },
      columnPinning: pinning,
      ...options?.state,
    },
    onSortingChange: on('sorting'),
    onColumnSizingChange: on('columnSizing'),
    onColumnVisibilityChange: on('columnVisibility'),
    onColumnOrderChange: on('columnOrder'),
  })
  return { table, kept, goneNote, scrollRef, scrollElement, narrow, cards: step === 'narrow' }
}
