import { api } from '@dclean/api'
import { queryOptions } from '@tanstack/react-query'

export const candidatesQuery = queryOptions({
  queryKey: ['candidates'],
  queryFn: () => api.listCandidates(),
})
