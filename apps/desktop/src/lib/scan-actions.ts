import { api } from '@dclean/api'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { stateQuery } from './section-queries.ts'

/** Starts a scan of a folder, or of the folder of the config when the root is null. */
export function useStartScan() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (root: string | null) => api.startScan(root),
    onSuccess: () => toast('The scan started.'),
    onSettled: () => queryClient.invalidateQueries({ queryKey: stateQuery.queryKey }),
    onError: (error) => toast(`The scan did not start: ${error.message}`),
  })
}

export function useCancelScan() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: () => api.cancelScan(),
    onSuccess: () => toast('The scan stopped.'),
    onSettled: () => queryClient.invalidateQueries({ queryKey: stateQuery.queryKey }),
    onError: (error) => toast(`The scan did not stop: ${error.message}`),
  })
}
