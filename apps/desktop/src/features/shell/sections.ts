import type { GuiRequest, GuiState } from '@dclean/api'
import type { QueryClient, QueryFunction } from '@tanstack/react-query'
import type { AnyRouter } from '@tanstack/react-router'

/** The docs site. The CLI help and the TUI help name the same URL (`DOCS_URL` in dclean-app). */
export const DOCS_URL = 'https://d0whc3r.github.io/dclean/'

/** A tab of the app. A route declares it in `staticData.section`; nothing else lists the sections. */
export interface Section {
  /** The id that the GUI link and the MCP `gui_navigate` tool use. */
  id: string
  label: string
  /** The place of the tab in the tab bar, lowest first. */
  order: number
  /** The page of the docs site that explains the tab, such as `guides/rules/`. */
  docs: string
  /** A query of a list: the tab shows its length. */
  count?: { queryKey: string[]; queryFn?: QueryFunction<readonly unknown[], string[]> }
  /** The part of the section in the GUI link of the MCP tools (`gui-link.ts`). */
  guiLink?: GuiLinkPart
}

/** What a section adds to the GUI link: the commands it applies and the fields it reports. */
export interface GuiLinkPart {
  /** Applies a command of the section, and ignores the commands of other parts. */
  apply: (request: GuiRequest) => void
  /** The fields of the report that the section owns, from what it shows now. */
  report: (queryClient: QueryClient) => Partial<GuiState>
  /** Calls `listener` when those fields change outside the query cache. Returns the unsubscribe. */
  subscribe: (listener: () => void) => () => void
}

declare module '@tanstack/react-router' {
  interface StaticDataRouteOption {
    section?: Section
  }
}

export interface SectionRoute extends Section {
  path: string
}

/** The sections of the routes of `router`, in tab order. */
export function sectionsOf(router: AnyRouter): SectionRoute[] {
  return Object.values<{ fullPath: string; options: { staticData?: { section?: Section } } }>(
    router.routesById,
  )
    .flatMap((route) => {
      const section = route.options.staticData?.section
      return section === undefined ? [] : [{ ...section, path: route.fullPath }]
    })
    .toSorted((a, b) => a.order - b.order)
}
