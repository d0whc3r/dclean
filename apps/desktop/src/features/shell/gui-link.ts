import { api, type GuiRequest, type GuiState } from '@dclean/api'
import { useQueryClient, type QueryClient } from '@tanstack/react-query'
import { useRouter } from '@tanstack/react-router'
import { useEffect } from 'react'

import { stateQuery } from '@/lib/section-queries'

import { sectionsOf } from './sections'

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
    case 'rescan':
      // The app already started the scan; read its state to show it.
      await queryClient.invalidateQueries({ queryKey: stateQuery.queryKey })
      return
    case 'set_filter':
    case 'select':
      // A section applies them: `staticData.section.guiLink` of its route.
      for (const { guiLink } of sectionsOf(router)) {
        guiLink?.apply(request)
      }
  }
}

/** Reports what the UI shows: the section, the state, and the fields of each section part. */
async function report(router: Router, queryClient: QueryClient): Promise<void> {
  const sections = sectionsOf(router)
  const state = queryClient.getQueryData(stateQuery.queryKey)
  const shown: GuiState = {
    section: sections.find(({ path }) => path === router.state.location.pathname)?.id ?? '',
    sections: sections.map(({ id }) => id),
    root: state?.root ?? '',
    scanning: state?.scanning ?? false,
    filter: null,
    shown: 0,
    selected: [],
    selected_bytes: 0,
  }
  for (const { guiLink } of sections) {
    Object.assign(shown, guiLink?.report(queryClient))
  }
  try {
    await api.reportUiState(shown)
  } catch (error) {
    console.warn('dclean: cannot report the UI state', error)
  }
}

/** Applies a command, then reports at once: the GUI link waits for this report to answer. */
async function onCommand(request: GuiRequest, router: Router, queryClient: QueryClient) {
  await applyCommand(request, router, queryClient)
  await report(router, queryClient)
}

/**
 * The UI side of the GUI link of the MCP `gui_*` tools (docs/api.md): it applies each
 * `gui_command` and reports after each change of the section, of the data, or of a section part.
 */
export function useGuiLink(): void {
  const router = useRouter()
  const queryClient = useQueryClient()

  useEffect(
    () => api.onGuiCommand((request) => void onCommand(request, router, queryClient)),
    [router, queryClient],
  )

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined
    const schedule = () => {
      clearTimeout(timer)
      timer = setTimeout(() => void report(router, queryClient), REPORT_DELAY_MS)
    }
    const stops = [
      router.subscribe('onResolved', schedule),
      queryClient.getQueryCache().subscribe((event) => {
        if (event.type === 'updated' && event.action.type === 'success') {
          schedule()
        }
      }),
      ...sectionsOf(router).flatMap(({ guiLink }) =>
        guiLink ? [guiLink.subscribe(schedule)] : [],
      ),
    ]
    schedule()
    return () => {
      clearTimeout(timer)
      for (const stop of stops) {
        stop()
      }
    }
  }, [router, queryClient])
}
