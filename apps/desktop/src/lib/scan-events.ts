import { api, type AppState, type Candidate, type ScanProgress } from '@dclean/api'
import { queryOptions, useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'

import { stateQuery } from './section-queries.ts'

/** The last progress of the running scan, which the scan events write; null when none runs. */
export const scanProgressQuery = queryOptions<ScanProgress | null>({
  queryKey: ['scan_progress'],
  queryFn: () => null,
  staleTime: Infinity,
})

/** True from a Stop until the scan ends, so the Stop button shows the pending cancel. */
export const scanStoppingQuery = queryOptions<boolean>({
  queryKey: ['scan_stopping'],
  queryFn: () => false,
  staleTime: Infinity,
})

/** The number of times that a scan replaced the results, or an export did. */
const scanReadsQuery = queryOptions<number>({
  queryKey: ['scan_reads'],
  queryFn: ({ client }) => client.getQueryData<number>(['scan_reads']) ?? 0,
  staleTime: Infinity,
})

/** Marks the results as replaced. Call it before the queries read them again. */
export function countScanRead(queryClient: QueryClient): void {
  queryClient.setQueryData(scanReadsQuery.queryKey, (reads = 0) => reads + 1)
}

/**
 * The key of a list that keeps its rows in place (`useKeptRows`): it changes when a scan replaces
 * the results, and it is null until `query` has read them, so only a change after that keeps rows.
 */
export function useKeepKey(query: { isFetching: boolean }): string | null {
  const reads = useQuery(scanReadsQuery).data ?? 0
  const [settled, setSettled] = useState<number | null>(null)
  if (settled !== reads && !query.isFetching) {
    setSettled(reads)
  }
  return settled === reads ? String(reads) : null
}

/** Clears the progress and the pending Stop, and reads every query again except the state. */
function finishScan(queryClient: QueryClient): void {
  queryClient.setQueryData(scanProgressQuery.queryKey, null)
  queryClient.setQueryData(scanStoppingQuery.queryKey, false)
  countScanRead(queryClient)
  void queryClient.invalidateQueries({ predicate: (query) => query.queryKey[0] !== 'state' })
}

/** Applies the state of a `scan_ended` event. */
export function endScan(queryClient: QueryClient, state: AppState): void {
  queryClient.setQueryData(stateQuery.queryKey, state)
  finishScan(queryClient)
}

/**
 * Applies the state of a `state_updated` event. On HTTP, a lagging client gets it in place of the
 * events that it lost, `scan_ended` too: a state that is not scanning ends a scan that the cache
 * still shows as running or with progress.
 */
export function updateState(queryClient: QueryClient, state: AppState): void {
  const running =
    queryClient.getQueryData(stateQuery.queryKey)?.scanning === true ||
    (queryClient.getQueryData(scanProgressQuery.queryKey) ?? null) !== null
  if (!state.scanning && running) {
    endScan(queryClient, state)
  } else {
    queryClient.setQueryData(stateQuery.queryKey, state)
  }
}

/**
 * Keeps the progress of the running scan. The first tree progress of a new scan ends the pending
 * Stop of the scan that it replaced, also when another client started the new scan.
 */
export function setProgress(queryClient: QueryClient, progress: ScanProgress): void {
  const before = queryClient.getQueryData(scanProgressQuery.queryKey)
  const newScan =
    progress.phase === 'tree' &&
    (before?.phase !== 'tree' || before.elapsed_ms > progress.elapsed_ms)
  if (newScan) {
    queryClient.setQueryData(scanStoppingQuery.queryKey, false)
  }
  queryClient.setQueryData(scanProgressQuery.queryKey, progress)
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
 * event, from a `state_updated` snapshot, or from the state poll as a fallback.
 */
export function useScanEvents(): ScanProgress | null {
  const queryClient = useQueryClient()
  const progress = useQuery(scanProgressQuery).data ?? null
  const scanning = useQuery(stateQuery).data?.scanning ?? false
  const wasScanning = useRef(scanning)

  useEffect(() => {
    const stopProgress = api.onScanProgress((p) => setProgress(queryClient, p))
    const stopFound = api.onScanFound((candidate) => addPreview(queryClient, candidate))
    // A short scan can end before the state poll sees it running, so the event reads the results.
    const stopEnded = api.onScanEnded((state) => endScan(queryClient, state))
    const stopUpdated = api.onStateUpdated((state) => updateState(queryClient, state))
    return () => {
      stopProgress()
      stopFound()
      stopEnded()
      stopUpdated()
    }
  }, [queryClient])

  useEffect(() => {
    if (wasScanning.current && !scanning) {
      finishScan(queryClient)
    }
    if (!wasScanning.current && scanning) {
      countScanRead(queryClient)
      // The candidates of the last scan are gone: read the previews of this one.
      void queryClient.invalidateQueries({ queryKey: ['candidates'] })
      // The tree of the last scan is gone too: read the cached tree of this one, if any.
      for (const queryKey of [['children'], ['path'], ['entry-at']]) {
        void queryClient.invalidateQueries({ queryKey })
      }
    }
    wasScanning.current = scanning
  }, [scanning, queryClient])

  return scanning ? progress : null
}
