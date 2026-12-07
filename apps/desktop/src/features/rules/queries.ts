import { api } from '@dclean/api'
import { queryOptions } from '@tanstack/react-query'

import { cachesQuery } from '@/features/caches/queries'

export const rulesQuery = queryOptions({
  queryKey: ['rules'],
  // `list_rules` counts the caches of the last `list_caches`, so the caches are listed first.
  queryFn: async ({ client }) => {
    await client.query({ ...cachesQuery, staleTime: 'static' })
    return api.listRules()
  },
})
