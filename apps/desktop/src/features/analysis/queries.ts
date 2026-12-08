import { api, type AnalysisFilter } from '@dclean/api'
import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import { throwWhenEmpty } from '@/lib/section-queries'

/** The metrics for `filter`. The last result stays on screen while a new filter loads. */
export const analysisQuery = (filter: AnalysisFilter) =>
  queryOptions({
    queryKey: ['analysis', filter],
    queryFn: () => api.analysis(filter),
    placeholderData: keepPreviousData,
    throwOnError: throwWhenEmpty,
  })

/** The newest scan of the current root against the scan before it. */
export const scanDiffQuery = () =>
  queryOptions({
    queryKey: ['scan_diff'],
    queryFn: () => api.scanDiff(),
    throwOnError: throwWhenEmpty,
  })
