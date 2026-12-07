import type { Candidate, Filter } from '@dclean/api'
import type { Safety } from '@dclean/ui/patterns/safety'

export interface Filters {
  q: string
  safety: ReadonlySet<Safety>
  ecosystem: string
  minBytes: number
}

/** Dangerous items stay hidden until the user shows them. */
export const DEFAULT_FILTERS: Filters = {
  q: '',
  safety: new Set<Safety>(['safe', 'caution']),
  ecosystem: '',
  minBytes: 0,
}

const MIB = 1024 ** 2

export const MIN_SIZES = [
  { bytes: 0, label: 'Any size' },
  { bytes: 100 * MIB, label: '100 MiB or more' },
  { bytes: 500 * MIB, label: '500 MiB or more' },
  { bytes: 1024 * MIB, label: '1 GiB or more' },
] as const

function matchesText(candidate: Candidate, q: string): boolean {
  return (
    q === '' ||
    candidate.path.toLowerCase().includes(q) ||
    (candidate.project?.toLowerCase().includes(q) ?? false)
  )
}

function matchesLists(candidate: Candidate, filters: Filters): boolean {
  return (
    filters.safety.has(candidate.safety) &&
    (filters.ecosystem === '' || candidate.ecosystem === filters.ecosystem)
  )
}

export function applyFilters(candidates: Candidate[], filters: Filters): Candidate[] {
  const q = filters.q.trim().toLowerCase()
  return candidates.filter(
    (candidate) =>
      matchesLists(candidate, filters) &&
      candidate.size >= filters.minBytes &&
      matchesText(candidate, q),
  )
}

/** The filters after a `set_filter` command of the GUI link: a null field keeps its filter. */
export function mergeFilter(filters: Filters, filter: Filter): Filters {
  return {
    q: filter.query ?? filters.q,
    safety: filter.safety === null ? filters.safety : new Set(filter.safety),
    ecosystem: filter.ecosystem ?? filters.ecosystem,
    minBytes: filter.min_bytes ?? filters.minBytes,
  }
}

/** The filters as the GUI link reports them. An empty ecosystem means all ecosystems. */
export function toFilter(filters: Filters): Filter {
  return {
    query: filters.q,
    safety: [...filters.safety],
    ecosystem: filters.ecosystem,
    min_bytes: filters.minBytes,
  }
}
