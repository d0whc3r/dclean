import type { GuiLinkPart } from '@/features/shell/sections'
import { sumSizes } from '@/lib/format'

import { countShown, mergeFilter, toFilter } from './filters'
import { candidatesQuery } from './queries'
import { getFilters, getRowSelection, setFilters, setRowSelection, subscribe } from './view'

/** The cleanup part of the GUI link: the `set_filter` and `select` commands, and their report. */
export const cleanupGuiLink: GuiLinkPart = {
  apply(request) {
    if (request.cmd === 'set_filter') {
      setFilters((filters) => mergeFilter(filters, request.filter))
    } else if (request.cmd === 'select') {
      setRowSelection(Object.fromEntries(request.paths.map((path) => [path, true as const])))
    }
  },
  report(queryClient) {
    const candidates = queryClient.getQueryData(candidatesQuery.queryKey) ?? []
    const filters = getFilters()
    const selection = getRowSelection()
    const picked = candidates.filter((candidate) => Object.hasOwn(selection, candidate.path))
    return {
      filter: toFilter(filters),
      shown: countShown(candidates, filters),
      selected: picked.map((candidate) => candidate.path),
      selected_bytes: sumSizes(picked),
    }
  },
  subscribe,
}
