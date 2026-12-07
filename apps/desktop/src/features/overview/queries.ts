import { api } from '@dclean/api'
import { queryOptions, useQuery } from '@tanstack/react-query'

import { cachesQuery } from '@/features/caches/queries'
import { candidatesQuery } from '@/features/cleanup/queries'
import { stateQuery, throwWhenEmpty } from '@/lib/section-queries'

/** How often the disk meter reads the volume again. A clean also refreshes it: it invalidates every query. */
export const DISK_POLL_MS = 5000

/**
 * The volume of the root. It polls only while the overview is mounted, and TanStack Query pauses
 * the poll while the window is hidden (`refetchIntervalInBackground` is false).
 */
export const diskQuery = queryOptions({
  queryKey: ['disk'],
  queryFn: () => api.diskUsage(),
  refetchInterval: DISK_POLL_MS,
})

/** The data of the overview: the state, the candidates, the caches, and the disk. */
export function useOverview() {
  return {
    state: useQuery(stateQuery).data,
    candidates: useQuery({ ...candidatesQuery, throwOnError: throwWhenEmpty }).data,
    caches: useQuery({ ...cachesQuery, throwOnError: throwWhenEmpty }).data,
    disk: useQuery({ ...diskQuery, throwOnError: throwWhenEmpty }).data,
  }
}
