import { api } from '@dclean/api'
import { queryOptions, useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { throwWhenEmpty } from '@/lib/section-queries'

export const cachesQuery = queryOptions({ queryKey: ['caches'], queryFn: () => api.listCaches() })

/** The caches of the Tool caches view: a failed first read goes to the error boundary. */
export function useCaches() {
  return useQuery({ ...cachesQuery, throwOnError: throwWhenEmpty })
}

/** Measures the caches again, for a change that dclean did not see. */
export function useRefreshCaches() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: () => api.refreshCaches(),
    onSuccess: (caches) => queryClient.setQueryData(cachesQuery.queryKey, caches),
    onError: (error) => toast.error(`The caches were not measured again: ${error.message}`),
  })
}
