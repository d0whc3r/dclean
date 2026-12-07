import { api, type ScanProgress } from '@dclean/api'
import { useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'

import { stateQuery } from './section-queries.ts'

/** Reads every query again except the state, after a scan ends. */
function invalidateResults(queryClient: QueryClient): Promise<void> {
  return queryClient.invalidateQueries({ predicate: (query) => query.queryKey[0] !== 'state' })
}

/**
 * Follows the scan events. It returns the progress of the running scan, and it reads the results
 * again when a scan ends: from the `scan_finished` event, or from the state poll as a fallback.
 */
export function useScanEvents(): ScanProgress | null {
  const queryClient = useQueryClient()
  const [progress, setProgress] = useState<ScanProgress | null>(null)
  const scanning = useQuery(stateQuery).data?.scanning ?? false
  const wasScanning = useRef(scanning)

  useEffect(() => {
    const stopProgress = api.onScanProgress(setProgress)
    // A short scan can end before the state poll sees it running, so the event reads the results.
    const stopFinished = api.onScanFinished((state) => {
      queryClient.setQueryData(stateQuery.queryKey, state)
      void invalidateResults(queryClient)
    })
    const stopUpdated = api.onStateUpdated((state) => {
      queryClient.setQueryData(stateQuery.queryKey, state)
    })
    return () => {
      stopProgress()
      stopFinished()
      stopUpdated()
    }
  }, [queryClient])

  useEffect(() => {
    if (wasScanning.current && !scanning) {
      setProgress(null)
      void invalidateResults(queryClient)
    }
    wasScanning.current = scanning
  }, [scanning, queryClient])

  return scanning ? progress : null
}
