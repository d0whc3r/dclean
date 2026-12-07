import { api, type AppState, type Candidate, type GuiRequest } from '@dclean/api'
import { useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query'
import { useLocation, useRouter } from '@tanstack/react-router'
import { useEffect } from 'react'

import { applyFilters, mergeFilter, toFilter, type Filters } from '@/features/cleanup/filters'
import {
  getFilters,
  getSelected,
  setFilters,
  setSelected,
  useFilters,
  useSelected,
} from '@/features/cleanup/view'
import { sumSizes } from '@/lib/format'
import { candidatesQuery, stateQuery } from '@/lib/queries'

import { sectionsOf, type SectionRoute } from './sections'

/** How long the UI waits for its state to settle before it reports it. */
const REPORT_DELAY_MS = 150

type Router = ReturnType<typeof useRouter>

async function applyCommand(
  request: GuiRequest,
  router: Router,
  queryClient: QueryClient,
): Promise<void> {
  switch (request.cmd) {
    case 'state':
      return
    case 'navigate': {
      // The app refuses an unknown id before it sends the command.
      const section = sectionsOf(router).find(({ id }) => id === request.section)
      if (section) {
        await router.navigate({ to: section.path })
      }
      return
    }
    case 'set_filter':
      setFilters(mergeFilter(getFilters(), request.filter))
      return
    case 'select':
      setSelected(() => new Set(request.paths))
      return
    case 'rescan':
      // The app already started the scan; read its state to show it.
      await queryClient.invalidateQueries({ queryKey: stateQuery.queryKey })
  }
}

/** What the UI shows: the inputs of a report. */
interface Snapshot {
  sections: SectionRoute[]
  pathname: string
  state: AppState | undefined
  candidates: Candidate[]
  filters: Filters
  selected: ReadonlySet<string>
}

async function report({ sections, pathname, state, candidates, filters, selected }: Snapshot) {
  const picked = candidates.filter((candidate) => selected.has(candidate.path))
  try {
    await api.reportUiState({
      section: sections.find(({ path }) => path === pathname)?.id ?? '',
      sections: sections.map(({ id }) => id),
      root: state?.root ?? '',
      scanning: state?.scanning ?? false,
      filter: toFilter(filters),
      shown: applyFilters(candidates, filters).length,
      selected: picked.map((candidate) => candidate.path),
      selected_bytes: sumSizes(picked),
    })
  } catch (error) {
    console.warn('dclean: cannot report the UI state', error)
  }
}

/** Applies a command, then reports at once: the GUI link waits for this report to answer. */
async function onCommand(request: GuiRequest, router: Router, queryClient: QueryClient) {
  await applyCommand(request, router, queryClient)
  await report({
    sections: sectionsOf(router),
    pathname: router.state.location.pathname,
    state: queryClient.getQueryData(stateQuery.queryKey),
    candidates: queryClient.getQueryData(candidatesQuery.queryKey) ?? [],
    filters: getFilters(),
    selected: getSelected(),
  })
}

/**
 * The UI side of the GUI link of the MCP `gui_*` tools (docs/api.md): it applies each
 * `gui_command` and reports the section, the filters, and the selection after each change.
 */
export function useGuiLink(): void {
  const router = useRouter()
  const queryClient = useQueryClient()
  const pathname = useLocation({ select: (location) => location.pathname })
  const state = useQuery(stateQuery).data
  const candidates = useQuery(candidatesQuery).data
  const filters = useFilters()
  const selected = useSelected()

  useEffect(
    () => api.onGuiCommand((request) => void onCommand(request, router, queryClient)),
    [router, queryClient],
  )

  useEffect(() => {
    const sections = sectionsOf(router)
    const snapshot = { sections, pathname, state, candidates: candidates ?? [], filters, selected }
    const timer = setTimeout(() => void report(snapshot), REPORT_DELAY_MS)
    return () => clearTimeout(timer)
  }, [router, pathname, state, candidates, filters, selected])
}
