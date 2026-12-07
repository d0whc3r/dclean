import { useEffect } from 'react'

import { linkedFilter, type CleanupSearch } from '@/lib/links'

import { DEFAULT_FILTERS, mergeFilter } from './filters'
import { setFilters } from './view'

/** A link from Overview or Analysis replaces the filters once; the user changes them after. */
export function useLinkedFilter({ ecosystem, safety, project }: CleanupSearch): void {
  useEffect(() => {
    const filter = linkedFilter({ ecosystem, safety, project })
    if (filter !== null) {
      setFilters(mergeFilter(DEFAULT_FILTERS, filter))
    }
  }, [ecosystem, safety, project])
}
