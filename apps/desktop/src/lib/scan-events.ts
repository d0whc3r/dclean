import { api, type Candidate, type ScanProgress } from '@dclean/api'
import { queryOptions, useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query'
import { useEffect, useRef } from 'react'

import { stateQuery } from './section-queries.ts'

/** The last progress of the running scan, which the scan events write; null when none runs. */
export const scanProgressQuery = queryOptions<ScanProgress | null>({
  queryKey: ['scan_progress'],
  queryFn: () => null,
  staleTime: Infinity,
})

/** Reads every query again except the state, after a scan ends. */
function invalidateResults(queryClient: QueryClient): Promise<void> {
  return queryClient.invalidateQueries({ predicate: (query) => query.queryKey[0] !== 'state' })
}

/** Adds a preview of the running scan to the candidate list, largest first. */
function addPreview(queryClient: QueryClient, candidate: Candidate) {
  queryClient.setQueryData<Candidate[]>(['candidates'], (list = []) =>
    [...list.filter((c) => c.path !== candidate.path), candidate].toSorted(
      (a, b) => b.size - a.size,
    ),
  )
}

/**
 * Follows the scan events. It returns the progress of the running scan, adds each `scan_found`
 * preview to the candidates, and reads the results again when a scan ends: from the `scan_ended`
 * event, or from the state poll as a fallback.
 */
export function useScanEvents(): ScanProgress | null {
  const queryClient = useQueryClient()
  const progress = useQuery(scanProgressQuery).data ?? null
  const scanning = useQuery(stateQuery).data?.scanning ?? false
  const wasScanning = useRef(scanning)

  useEffect(() => {
    const stopProgress = api.onScanProgress((p) => {
      queryClient.setQueryData(scanProgressQuery.queryKey, p)
    })
    const stopFound = api.onScanFound((candidate) => addPreview(queryClient, candidate))
    // A short scan can end before the state poll sees it running, so the event reads the results.
    const stopEnded = api.onScanEnded((state) => {
      queryClient.setQueryData(stateQuery.queryKey, state)
      queryClient.setQueryData(scanProgressQuery.queryKey, null)
      void invalidateResults(queryClient)
    })
    const stopUpdated = api.onStateUpdated((state) => {
      queryClient.setQueryData(stateQuery.queryKey, state)
    })
    return () => {
      stopProgress()
      stopFound()
      stopEnded()
      stopUpdated()
    }
  }, [queryClient])

  useEffect(() => {
    if (wasScanning.current && !scanning) {
      queryClient.setQueryData(scanProgressQuery.queryKey, null)
      void invalidateResults(queryClient)
    }
    if (!wasScanning.current && scanning) {
      // The candidates of the last scan are gone: read the previews of this one.
      void queryClient.invalidateQueries({ queryKey: ['candidates'] })
    }
    wasScanning.current = scanning
  }, [scanning, queryClient])

  return scanning ? progress : null
}
