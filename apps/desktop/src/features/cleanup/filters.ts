import type { Candidate, Filter } from '@dclean/api'
import type { Safety } from '@dclean/ui/patterns/safety'
import type { ColumnFiltersState, FilterFn } from '@tanstack/react-table'

import type { Features } from '@/components/data-table/features'
import { linkedFilter, type CleanupSearch } from '@/lib/links'

/** The filters of the cleanup table: the search is the global filter, the rest are column filters. */
export interface CleanupFilters {
  globalFilter: string
  columnFilters: ColumnFiltersState
}

/** The column of each field of the GUI link `Filter`. The Rule column filters by ecosystem. */
export const FILTER_COLUMN = { safety: 'safety', ecosystem: 'rule', minBytes: 'size' } as const

/** The column whose filter keeps the candidates of one rule, by the exact rule id. */
export const RULE_ID_COLUMN = 'path'

const LEVELS: readonly Safety[] = ['safe', 'caution', 'dangerous']

/** Dangerous items stay hidden until the user shows them. */
export const DEFAULT_SAFETY: readonly Safety[] = ['safe', 'caution']

export const DEFAULT_FILTERS: CleanupFilters = {
  globalFilter: '',
  columnFilters: [{ id: FILTER_COLUMN.safety, value: DEFAULT_SAFETY }],
}

const MIB = 1024 ** 2

export const MIN_SIZES = [
  { bytes: 0, label: 'Any size' },
  { bytes: 100 * MIB, label: '100 MiB or more' },
  { bytes: 500 * MIB, label: '500 MiB or more' },
  { bytes: 1024 * MIB, label: '1 GiB or more' },
] as const

/**
 * Whether the path or the project folder of `candidate` contains the search, without case, or the
 * search is its project group key. The group key lets a link to a repository keep its linked
 * worktrees.
 */
export function matchesQuery(candidate: Candidate, query: unknown): boolean {
  const raw = typeof query === 'string' ? query.trim() : ''
  const q = raw.toLowerCase()
  return (
    candidate.group.key === raw ||
    [candidate.path, candidate.project ?? ''].some((text) => text.toLowerCase().includes(q))
  )
}

/** Whether `candidate` passes the filter `value` of the column `id`. */
export function matchesColumn(candidate: Candidate, id: string, value: unknown): boolean {
  switch (id) {
    case FILTER_COLUMN.safety:
      return Array.isArray(value) && value.includes(candidate.safety)
    case FILTER_COLUMN.ecosystem:
      return candidate.ecosystem === value
    case FILTER_COLUMN.minBytes:
      return typeof value === 'number' && candidate.size >= value
    case RULE_ID_COLUMN:
      return candidate.rule_id === value
    default:
      return true
  }
}

/** The `filterFn` of the filtered columns of the cleanup table. */
export const columnFilter: FilterFn<Features, Candidate> = (row, id, value) =>
  matchesColumn(row.original, id, value)

/** The `globalFilterFn` of the cleanup table. */
export const queryFilter: FilterFn<Features, Candidate> = (row, _id, value) =>
  matchesQuery(row.original, value)

/** The number of candidates that the table shows with `filters`, for the GUI link report. */
export function countShown(candidates: Candidate[], filters: CleanupFilters): number {
  return candidates.filter(
    (candidate) =>
      matchesQuery(candidate, filters.globalFilter) &&
      filters.columnFilters.every((filter) => matchesColumn(candidate, filter.id, filter.value)),
  ).length
}

/** The value of the filter of the column `id`, or undefined when the column is not filtered. */
export function filterValue(filters: CleanupFilters, id: string): unknown {
  return filters.columnFilters.find((filter) => filter.id === id)?.value
}

/** `filters` with the filter of the column `id` set to `value`. An undefined value removes it. */
export function withFilter(filters: CleanupFilters, id: string, value?: unknown): CleanupFilters {
  const others = filters.columnFilters.filter((filter) => filter.id !== id)
  return {
    ...filters,
    columnFilters: value === undefined ? others : [...others, { id, value }],
  }
}

/** The filters after a `set_filter` command of the GUI link: a null field keeps its filter. */
export function mergeFilter(filters: CleanupFilters, filter: Filter): CleanupFilters {
  let next: CleanupFilters = { ...filters, globalFilter: filter.query ?? filters.globalFilter }
  if (filter.safety !== null) {
    next = withFilter(next, FILTER_COLUMN.safety, filter.safety)
  }
  if (filter.ecosystem !== null) {
    next = withFilter(next, FILTER_COLUMN.ecosystem, filter.ecosystem || undefined)
  }
  if (filter.min_bytes !== null) {
    next = withFilter(next, FILTER_COLUMN.minBytes, filter.min_bytes || undefined)
  }
  return next
}

/** The filters as the GUI link reports them. An empty ecosystem means all ecosystems. */
export function toFilter(filters: CleanupFilters): Filter {
  const safety = filterValue(filters, FILTER_COLUMN.safety)
  const ecosystem = filterValue(filters, FILTER_COLUMN.ecosystem)
  const minBytes = filterValue(filters, FILTER_COLUMN.minBytes)
  return {
    query: filters.globalFilter,
    safety: Array.isArray(safety) ? LEVELS.filter((level) => safety.includes(level)) : [...LEVELS],
    ecosystem: typeof ecosystem === 'string' ? ecosystem : '',
    min_bytes: typeof minBytes === 'number' ? minBytes : 0,
  }
}

/** The filters that a link sets once, from the defaults; null when the link sets no filter. */
export function linkedFilters(search: CleanupSearch): CleanupFilters | null {
  const filter = linkedFilter(search)
  if (filter === null) {
    return null
  }
  const filters = mergeFilter(DEFAULT_FILTERS, filter)
  return search.rule === undefined ? filters : withFilter(filters, RULE_ID_COLUMN, search.rule)
}
