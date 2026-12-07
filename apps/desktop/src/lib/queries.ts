import { api } from '@dclean/api'
import { queryOptions, type QueryClient } from '@tanstack/react-query'

/** How often the state is read again while a scan runs, in case an event does not arrive. */
const SCANNING_POLL_MS = 2000

/**
 * The `throwOnError` of the data of a section: a read that fails before any data arrives goes to
 * the error boundary of the section. A failed read again keeps the data on screen.
 */
export function throwWhenEmpty(_error: Error, query: { state: { data: unknown } }): boolean {
  return query.state.data === undefined
}

export const stateQuery = queryOptions({
  queryKey: ['state'],
  queryFn: () => api.getState(),
  refetchInterval: (query) => (query.state.data?.scanning === true ? SCANNING_POLL_MS : false),
})

export const candidatesQuery = queryOptions({
  queryKey: ['candidates'],
  queryFn: () => api.listCandidates(),
})

export const cachesQuery = queryOptions({ queryKey: ['caches'], queryFn: () => api.listCaches() })

export const rulesQuery = queryOptions({
  queryKey: ['rules'],
  // `list_rules` counts the caches of the last `list_caches`, so the caches are listed first.
  queryFn: async ({ client }) => {
    await client.query({ ...cachesQuery, staleTime: 'static' })
    return api.listRules()
  },
})

export const diskQuery = queryOptions({ queryKey: ['disk'], queryFn: () => api.diskUsage() })

export const historyQuery = queryOptions({ queryKey: ['history'], queryFn: () => api.history() })

export const configQuery = queryOptions({ queryKey: ['config'], queryFn: () => api.getConfig() })

export function childrenQuery(node: number) {
  return queryOptions({ queryKey: ['children', node], queryFn: () => api.listChildren(node) })
}

export function pathQuery(node: number) {
  return queryOptions({ queryKey: ['path', node], queryFn: () => api.nodePath(node) })
}

/** Reads every query again except the state: after a scan ends, or after a cleanup. */
export function invalidateResults(queryClient: QueryClient): Promise<void> {
  return queryClient.invalidateQueries({ predicate: (query) => query.queryKey[0] !== 'state' })
}
