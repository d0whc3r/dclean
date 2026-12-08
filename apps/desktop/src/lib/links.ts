import type { Filter, Safety } from '@dclean/api'

/**
 * The filters that a link puts in the URL of a section, and their parsers for `validateSearch`.
 * A value of the wrong type becomes undefined, so a stale or hand-written link still opens the
 * section, and the router leaves an undefined value out of the URL.
 */

type Search = Record<string, unknown>

const SAFETIES: readonly Safety[] = ['safe', 'caution', 'dangerous']

function text(value: unknown): string | undefined {
  return typeof value === 'string' && value !== '' ? value : undefined
}

export interface CleanupSearch {
  /** The candidate to show. */
  path?: string
  ecosystem?: string
  safety?: Safety
  /** The project folder, as the search text of the table. */
  project?: string
}

export function cleanupSearch(search: Search): CleanupSearch {
  const safety = SAFETIES.find((level) => level === search.safety)
  return {
    path: text(search.path),
    ecosystem: text(search.ecosystem),
    safety,
    project: text(search.project),
  }
}

/** The cleanup filter of a link, for `mergeFilter`; null when the link sets no filter. */
export function linkedFilter(search: CleanupSearch): Filter | null {
  if (
    search.ecosystem === undefined &&
    search.safety === undefined &&
    search.project === undefined
  ) {
    return null
  }
  return {
    query: search.project ?? '',
    // A link to a level shows that level only; without one, every level shows.
    safety: search.safety === undefined ? [...SAFETIES] : [search.safety],
    ecosystem: search.ecosystem ?? '',
    min_bytes: 0,
  }
}

export interface CachesSearch {
  path?: string
  ecosystem?: string
}

export function cachesSearch(search: Search): CachesSearch {
  return { path: text(search.path), ecosystem: text(search.ecosystem) }
}

/** The search text of a table, such as a rule id. */
export interface QuerySearch {
  q?: string
}

export function querySearch(search: Search): QuerySearch {
  return { q: text(search.q) }
}

export interface HistorySearch extends QuerySearch {
  /** Only the failed cleanups. */
  failed?: true
}

export function historySearch(search: Search): HistorySearch {
  const failed = search.failed === true || search.failed === 1 || search.failed === '1'
  return { q: text(search.q), failed: failed ? (true as const) : undefined }
}

export interface ExplorerSearch {
  node?: number
  /** A path of the last scan; the Explorer opens its node. */
  path?: string
}

export function explorerSearch(search: Search): ExplorerSearch {
  const node = Number(search.node)
  const valid = search.node !== undefined && Number.isInteger(node) && node >= 0
  return { node: valid ? node : undefined, path: text(search.path) }
}

export interface DuplicatesSearch {
  /** The folder to read, such as a folder of the Explorer. */
  root?: string
}

export function duplicatesSearch(search: Search): DuplicatesSearch {
  return { root: text(search.root) }
}
