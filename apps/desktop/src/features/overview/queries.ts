import { api } from '@dclean/api'
import { queryOptions, useQuery } from '@tanstack/react-query'

import { cachesQuery } from '@/features/caches/queries'
import { candidatesQuery } from '@/features/cleanup/queries'
import { stateQuery, throwWhenEmpty } from '@/lib/section-queries'

const diskQuery = queryOptions({ queryKey: ['disk'], queryFn: () => api.diskUsage() })

/** The data of the overview: the state, the candidates, the caches, and the disk. */
export function useOverview() {
  return {
    state: useQuery(stateQuery).data,
    candidates: useQuery({ ...candidatesQuery, throwOnError: throwWhenEmpty }).data,
    caches: useQuery({ ...cachesQuery, throwOnError: throwWhenEmpty }).data,
    disk: useQuery({ ...diskQuery, throwOnError: throwWhenEmpty }).data,
  }
}
