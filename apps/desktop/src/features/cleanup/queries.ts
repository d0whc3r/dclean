import { api } from '@dclean/api'
import { queryOptions } from '@tanstack/react-query'

export const candidatesQuery = queryOptions({
  queryKey: ['candidates'],
  queryFn: () => api.listCandidates(),
})

export const worktreesQuery = queryOptions({
  queryKey: ['worktrees'],
  queryFn: () => api.listWorktrees(),
})
