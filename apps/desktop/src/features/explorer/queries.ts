import { api, ApiError, type PathCrumb, type TreeEntry } from '@dclean/api'
import { queryOptions, useQuery } from '@tanstack/react-query'

import { appsQuery } from '@/features/apps/queries'
import { cachesQuery } from '@/features/caches/queries'
import { candidatesQuery } from '@/features/cleanup/queries'
import { stateQuery, throwWhenEmpty } from '@/lib/section-queries'

import { childPath, entryLink } from './entry-link'
import { findingsUnder, type EntryInfo } from './findings'

function childrenQuery(node: number) {
  return queryOptions({ queryKey: ['children', node], queryFn: () => api.listChildren(node) })
}

function pathQuery(node: number) {
  return queryOptions({ queryKey: ['path', node], queryFn: () => api.nodePath(node) })
}

/**
 * The summary of the last scan, the scan export it comes from, and the children, the crumbs, and
 * the absolute path of a folder of that scan.
 */
export function useFolder(node: number) {
  const state = useQuery(stateQuery).data
  const summary = state?.summary
  const children = useQuery({
    ...childrenQuery(node),
    enabled: summary != null,
    // The core refuses a node that the last scan does not have: the view shows MissingFolder.
    throwOnError: (error, query) =>
      throwWhenEmpty(error, query) && !(error instanceof ApiError && error.kind === 'server'),
  })
  const crumbs = useQuery({ ...pathQuery(node), enabled: summary != null }).data ?? []
  const here = crumbs.at(-1)
  const path = here === undefined ? null : childPath(crumbs.slice(0, -1), here.name)
  return { summary, imported: state?.imported, children, crumbs, path }
}

/** The entry of `path` in the last scan, for a link with a path. */
export function useLinkedEntry(path: string | undefined) {
  return useQuery({
    queryKey: ['entry-at', path],
    queryFn: () => api.entryAt(path ?? ''),
    enabled: path !== undefined,
    retry: false,
  })
}

/**
 * The path, the findings, and the section link of each entry of the folder of `crumbs`. An export
 * has neither: its paths are not on this machine, also when a path exists here.
 */
export function useEntryInfo(
  crumbs: PathCrumb[],
  imported: boolean,
): (entry: TreeEntry) => EntryInfo {
  const candidates = useQuery(candidatesQuery).data ?? []
  const caches = useQuery(cachesQuery).data ?? []
  const apps = useQuery(appsQuery).data ?? []
  return (entry) => {
    const path = childPath(crumbs, entry.name)
    if (imported) {
      return { entry, path, findings: [], link: null }
    }
    return {
      entry,
      path,
      findings: findingsUnder(path, candidates),
      link: entryLink(path, candidates, caches, apps),
    }
  }
}
