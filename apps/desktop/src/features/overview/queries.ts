import { api } from '@dclean/api'
import { queryOptions, useQuery } from '@tanstack/react-query'

import { cachesQuery } from '@/features/caches/queries'
import { candidatesQuery } from '@/features/cleanup/queries'
import { useJobs } from '@/lib/job-queries'
import { sessionJobTotals } from '@/lib/jobs'
import { stateQuery, throwWhenEmpty } from '@/lib/section-queries'

/** Prefix of every disk query key, used to invalidate all disk entries at once. */
export const DISK_QUERY_PREFIX = ['disk'] as const

/** Passive poll interval for the disk meter; scan, job, and focus events refresh immediately. */
export const DISK_POLL_MS = 20_000

/**
 * The volume of `root`. Shared between the persistent TopBar meter and the Overview panel so
 * there is a single cache entry (`['disk', root]`) and no duplicate requests. Polling pauses
 * when the window is hidden (`refetchIntervalInBackground` is false).
 */
export function diskQuery(root: string) {
  return queryOptions({
    queryKey: [...DISK_QUERY_PREFIX, root] as const,
    queryFn: () => api.diskUsage(root),
    refetchInterval: DISK_POLL_MS,
    refetchIntervalInBackground: false,
    refetchOnWindowFocus: 'always',
  })
}

/** The size and item count of the Trash, measured again after a job that changes it. */
export const trashQuery = queryOptions({
  queryKey: ['trash'],
  queryFn: () => api.trashStatus(),
})

/** The stale experiments of the last scan; a scan event refetches them. */
export const staleExperimentsQuery = queryOptions({
  queryKey: ['stale_experiments'],
  queryFn: () => api.listStaleExperiments(),
})

/** The growth alerts of the current root; a scan event refetches them. */
export const alertsQuery = queryOptions({
  queryKey: ['alerts'],
  queryFn: () => api.checkAlerts(),
})

/** The data of the overview: the state, the candidates, the caches, the disk, the Trash, the totals of the jobs of this session, the alerts, and the stale experiments. */
export function useOverview() {
  const state = useQuery(stateQuery).data
  const candidates = useQuery({ ...candidatesQuery, throwOnError: throwWhenEmpty }).data
  const caches = useQuery({ ...cachesQuery, throwOnError: throwWhenEmpty }).data
  return {
    state,
    candidates,
    caches,
    disk: useQuery({
      ...diskQuery(state?.root ?? ''),
      enabled: state !== undefined,
      throwOnError: throwWhenEmpty,
    }).data,
    trash: useQuery(trashQuery).data,
    session: sessionJobTotals(useJobs(), candidates ?? [], caches ?? []),
    alerts: useQuery(alertsQuery).data?.alerts,
    experiments: useQuery(staleExperimentsQuery).data,
  }
}
