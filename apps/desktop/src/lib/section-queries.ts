import { api } from '@dclean/api'
import { queryOptions } from '@tanstack/react-query'

/** How often the state is read again while a scan runs, in case an event does not arrive. */
const SCANNING_POLL_MS = 2000

/** The state of the app: the root and whether a scan runs. Every section reads it. */
export const stateQuery = queryOptions({
  queryKey: ['state'],
  queryFn: () => api.getState(),
  refetchInterval: (query) => (query.state.data?.scanning === true ? SCANNING_POLL_MS : false),
})

/**
 * The `throwOnError` of the data of a section: a read that fails before any data arrives goes to
 * the error boundary of the section. A failed read again keeps the data on screen.
 */
export function throwWhenEmpty(_error: Error, query: { state: { data: unknown } }): boolean {
  return query.state.data === undefined
}
