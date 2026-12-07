import { api, ApiError } from '@dclean/api'
import { queryOptions, useQuery } from '@tanstack/react-query'

import { stateQuery, throwWhenEmpty } from '@/lib/section-queries'

function childrenQuery(node: number) {
  return queryOptions({ queryKey: ['children', node], queryFn: () => api.listChildren(node) })
}

function pathQuery(node: number) {
  return queryOptions({ queryKey: ['path', node], queryFn: () => api.nodePath(node) })
}

/** The summary of the last scan, and the children and the path of a folder of that scan. */
export function useFolder(node: number) {
  const summary = useQuery(stateQuery).data?.summary
  const children = useQuery({
    ...childrenQuery(node),
    enabled: summary != null,
    // The core refuses a node that the last scan does not have: the view shows MissingFolder.
    throwOnError: (error, query) =>
      throwWhenEmpty(error, query) && !(error instanceof ApiError && error.kind === 'server'),
  })
  const crumbs = useQuery({ ...pathQuery(node), enabled: summary != null }).data ?? []
  return { summary, children, crumbs }
}
