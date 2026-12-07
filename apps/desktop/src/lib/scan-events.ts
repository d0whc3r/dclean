import { api, type ScanProgress } from '@dclean/api'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'

import { invalidateResults, stateQuery } from './queries.ts'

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
    const stopFinished = api.onScanFinished((state) => {
      queryClient.setQueryData(stateQuery.queryKey, state)
    })
    return () => {
      stopProgress()
      stopFinished()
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
