import { api } from '@dclean/api'
import { queryOptions } from '@tanstack/react-query'

export const cachesQuery = queryOptions({ queryKey: ['caches'], queryFn: () => api.listCaches() })
