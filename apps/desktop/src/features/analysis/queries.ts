import { api, type AnalysisFilter } from '@dclean/api'
import { keepPreviousData, queryOptions, useQuery } from '@tanstack/react-query'
import { useMemo } from 'react'

import { cachesQuery } from '@/features/caches/queries'
import { candidatesQuery } from '@/features/cleanup/queries'
import { throwWhenEmpty } from '@/lib/section-queries'

import { type RuleSpace, ruleSpace } from './chart-data'
import type { AnalysisForm } from './filters'
import { inScope } from './findings'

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

/** The cleanable rules of the last scan, candidates and caches, in the scope of `form`. */
export function useRuleSpace(form: AnalysisForm): RuleSpace[] | undefined {
  const candidates = useQuery({ ...candidatesQuery, throwOnError: throwWhenEmpty }).data
  const caches = useQuery({ ...cachesQuery, throwOnError: throwWhenEmpty }).data
  return useMemo(
    () =>
      candidates === undefined || caches === undefined
        ? undefined
        : ruleSpace(inScope(candidates, form), inScope(caches, form)),
    [candidates, caches, form],
  )
}
