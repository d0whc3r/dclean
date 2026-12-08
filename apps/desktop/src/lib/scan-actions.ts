import { api } from '@dclean/api'
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { scanStoppingQuery } from './scan-events.ts'
import { stateQuery } from './section-queries.ts'

/** Starts a scan of a folder, or of the folder of the config when the root is null. */
export function useStartScan() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (root: string | null) => api.startScan(root),
    // A replaced scan sends no `scan_ended`, so its pending Stop ends here.
    onMutate: () => queryClient.setQueryData(scanStoppingQuery.queryKey, false),
    onSuccess: () => toast('The scan started.'),
    onSettled: () => queryClient.invalidateQueries({ queryKey: stateQuery.queryKey }),
    onError: (error) => toast(`The scan did not start: ${error.message}`),
  })
}

/** True from a Stop until the scan ends. */
export function useScanStopping(): boolean {
  return useQuery(scanStoppingQuery).data ?? false
}

export function useCancelScan() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: () => api.cancelScan(),
    // The scan ends with `scan_ended`, which clears the flag.
    onMutate: () => queryClient.setQueryData(scanStoppingQuery.queryKey, true),
    onSettled: () => queryClient.invalidateQueries({ queryKey: stateQuery.queryKey }),
    onError: (error) => {
      queryClient.setQueryData(scanStoppingQuery.queryKey, false)
      toast(`The scan did not stop: ${error.message}`)
    },
  })
}
