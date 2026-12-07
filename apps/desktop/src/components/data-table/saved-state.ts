import type {
  ColumnOrderState,
  ColumnSizingState,
  ColumnVisibilityState,
  SortingState,
} from '@tanstack/react-table'

/** The parts of the state of a table that the user sets, saved per table in localStorage. */
export interface SavedState {
  sorting: SortingState
  columnSizing: ColumnSizingState
  columnVisibility: ColumnVisibilityState
  columnOrder: ColumnOrderState
}

function isObject(value: unknown): value is object {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function isSort(item: unknown): boolean {
  if (!isObject(item)) {
    return false
  }
  return (
    'id' in item && typeof item.id === 'string' && 'desc' in item && typeof item.desc === 'boolean'
  )
}

function isSorting(value: unknown): value is SortingState {
  return Array.isArray(value) && value.every((item: unknown) => isSort(item))
}

function isSizing(value: unknown): value is ColumnSizingState {
  return (
    isObject(value) &&
    Object.values(value).every((size: unknown) => typeof size === 'number' && size > 0)
  )
}

function isVisibility(value: unknown): value is ColumnVisibilityState {
  return isObject(value) && Object.values(value).every((shown) => typeof shown === 'boolean')
}

function isOrder(value: unknown): value is ColumnOrderState {
  return Array.isArray(value) && value.every((id) => typeof id === 'string')
}

/** The saved state in `raw`. A part that is missing or not valid is left out, so its default applies. */
export function parseSaved(raw: string | null): Partial<SavedState> {
  let value: unknown = null
  try {
    value = JSON.parse(raw ?? 'null')
  } catch {
    return {}
  }
  if (!isObject(value)) {
    return {}
  }
  const fields = new Map<string, unknown>(Object.entries(value))
  const saved: Partial<SavedState> = {}
  const sorting = fields.get('sorting')
  const columnSizing = fields.get('columnSizing')
  const columnVisibility = fields.get('columnVisibility')
  const columnOrder = fields.get('columnOrder')
  if (isSorting(sorting)) {
    saved.sorting = sorting
  }
  if (isSizing(columnSizing)) {
    saved.columnSizing = columnSizing
  }
  if (isVisibility(columnVisibility)) {
    saved.columnVisibility = columnVisibility
  }
  if (isOrder(columnOrder)) {
    saved.columnOrder = columnOrder
  }
  return saved
}

function key(id: string) {
  return `dclean.table.${id}`
}

/** The saved state of the table `id`, or nothing when the storage is not available. */
export function loadSaved(id: string): Partial<SavedState> {
  try {
    return parseSaved(localStorage.getItem(key(id)))
  } catch {
    return {}
  }
}

export function saveState(id: string, state: SavedState): void {
  try {
    localStorage.setItem(key(id), JSON.stringify(state))
  } catch {
    // ponytail: a full or blocked storage keeps the state for this session only; add a notice if users lose layouts.
  }
}
