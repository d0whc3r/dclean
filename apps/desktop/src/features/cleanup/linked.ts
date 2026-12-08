import { useEffect } from 'react'

import type { CleanupSearch } from '@/lib/links'

import { linkedFilters } from './filters'
import { setFilters } from './view'

/** A link from Overview, Analysis, or Rules replaces the filters once; the user changes them after. */
export function useLinkedFilter({ ecosystem, safety, project, rule }: CleanupSearch): void {
  useEffect(() => {
    const filters = linkedFilters({ ecosystem, safety, project, rule })
    if (filters !== null) {
      setFilters(filters)
    }
  }, [ecosystem, safety, project, rule])
}
