import type { Filter, Value } from '@dclean/api'

import type { GuiLinkPart } from '@/features/shell/sections'
import { sumSizes } from '@/lib/format'

import { applyFilters, mergeFilter, toFilter } from './filters'
import { candidatesQuery } from './queries'
import { getFilters, getSelected, setFilters, setSelected, subscribe } from './view'

/** The app checks each field of the filter before it sends the command; this tells TypeScript. */
function isFilter(value: Value): value is Filter {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/** The cleanup part of the GUI link: the `set_filter` and `select` commands, and their report. */
export const cleanupGuiLink: GuiLinkPart = {
  apply(request) {
    if (request.cmd === 'set_filter' && isFilter(request.filter)) {
      setFilters(mergeFilter(getFilters(), request.filter))
    } else if (request.cmd === 'select') {
      setSelected(() => new Set(request.paths))
    }
  },
  report(queryClient) {
    const candidates = queryClient.getQueryData(candidatesQuery.queryKey) ?? []
    const filters = getFilters()
    const selected = getSelected()
    const picked = candidates.filter((candidate) => selected.has(candidate.path))
    return {
      filter: toFilter(filters),
      shown: applyFilters(candidates, filters).length,
      selected: picked.map((candidate) => candidate.path),
      selected_bytes: sumSizes(picked),
    }
  },
  subscribe,
}
