import type { QueryFunction } from '@tanstack/react-query'
import type { AnyRouter } from '@tanstack/react-router'

/** A tab of the app. A route declares it in `staticData.section`; nothing else lists the sections. */
export interface Section {
  /** The id that the GUI link and the MCP `gui_navigate` tool use. */
  id: string
  label: string
  /** The place of the tab in the tab bar, lowest first. */
  order: number
  /** A query of a list: the tab shows its length. */
  count?: { queryKey: string[]; queryFn?: QueryFunction<readonly unknown[], string[]> }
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
