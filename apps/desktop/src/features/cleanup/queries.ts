import { api } from '@dclean/api'
import { queryOptions, useQuery } from '@tanstack/react-query'

import { useKeepKey } from '@/lib/scan-events'

export const candidatesQuery = queryOptions({
  queryKey: ['candidates'],
  queryFn: () => api.listCandidates(),
})

/** The `useKeepKey` of the candidates. */
export function useCandidatesKeepKey(): string | null {
  return useKeepKey(useQuery(candidatesQuery))
}

export const worktreesQuery = queryOptions({
  queryKey: ['worktrees'],
  queryFn: () => api.listWorktrees(),
})
