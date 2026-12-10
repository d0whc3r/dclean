import { api, type Job, type JobRequest } from '@dclean/api'
import {
  queryOptions,
  useMutation,
  useQuery,
  useQueryClient,
  type QueryClient,
} from '@tanstack/react-query'
import { useEffect } from 'react'
import { toast } from 'sonner'

import {
  isActive,
  isEnded,
  jobInvalidations,
  jobMessage,
  latestByPath,
  SIZE_QUERIES,
  upsertJob,
} from './jobs.ts'

/** The jobs of this session, oldest first. The `job_updated` events keep them current. */
export const jobsQuery = queryOptions({ queryKey: ['jobs'], queryFn: () => api.listJobs() })

/** One toast per job, which each change of the job updates. */
function showToast(job: Job) {
  const options = { id: `job-${job.id}` }
  const message = jobMessage(job)
  if (!isEnded(job.state)) {
    toast.loading(message, options)
  } else if (job.state === 'failed') {
    toast.error(message, options)
  } else if (job.state === 'done') {
    toast.success(message, options)
  } else {
    toast(message, options)
  }
}

/** Takes a job change into the jobs query, updates its toast, and reads again what it changed. */
function onJob(queryClient: QueryClient, job: Job) {
  const previous = queryClient
    .getQueryData(jobsQuery.queryKey)
    ?.find((known) => known.id === job.id)
  if (previous !== undefined && previous.state === job.state && isEnded(job.state)) {
    return
  }
  queryClient.setQueryData(jobsQuery.queryKey, (jobs = []) => upsertJob(jobs, job))
  if (previous?.state !== job.state) {
    showToast(job)
  }
  const ran = job.state === 'done' || previous?.state === 'running'
  for (const queryKey of jobInvalidations(job, ran)) {
    void queryClient.invalidateQueries({ queryKey })
  }
}

/**
 * Reads the sizes again at each `state_updated` event outside a scan: a settled cleanup sends one,
 * also when only a cache outside the scan changed. It is the one path that reads the sizes again
 * after a job, and a lagging client of `dclean web` gets it in place of the lost `job_updated`
 * events.
 */
function followSizes(queryClient: QueryClient): () => void {
  return api.onStateUpdated((state) => {
    if (state.scanning) {
      return
    }
    for (const queryKey of SIZE_QUERIES) {
      void queryClient.invalidateQueries({ queryKey })
    }
  })
}

/** Follows the `job_updated` and `state_updated` events for the whole UI. The shell mounts it once. */
export function useJobEvents() {
  const queryClient = useQueryClient()
  useEffect(() => {
    const stopJobs = api.onJobUpdated((job) => onJob(queryClient, job))
    const stopSizes = followSizes(queryClient)
    return () => {
      stopJobs()
      stopSizes()
    }
  }, [queryClient])
}

/** The jobs of this session. */
export function useJobs(): Job[] {
  return useQuery(jobsQuery).data ?? []
}

/** The newest job of each path. */
export function useJobsByPath(): Map<string, Job> {
  return useQuery({ ...jobsQuery, select: latestByPath }).data ?? new Map<string, Job>()
}

/** The newest job of a path, and whether it still waits or runs. */
export function usePathJob(path: string): { job: Job | undefined; active: boolean } {
  const job = useJobsByPath().get(path)
  return { job, active: isActive(job) }
}

/** Takes the jobs that a start returned. An event can bring a job first, and then it is newer. */
function onStarted(queryClient: QueryClient, jobs: Job[]) {
  const known = new Set(queryClient.getQueryData(jobsQuery.queryKey)?.map(({ id }) => id))
  for (const job of jobs) {
    if (!known.has(job.id)) {
      onJob(queryClient, job)
    }
  }
}

/** Queues cleanups as jobs. The events report each change. */
export function useStartJobs() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (items: JobRequest[]) => api.startJobs(items),
    onSuccess: (jobs) => onStarted(queryClient, jobs),
    onError: (error) => toast.error(`Nothing was queued: ${error.message}`),
  })
}

/** Starts the removal of rows of an items table of a cache: one job per row, run in turn. */
export function useRemoveItems() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ path, table, rows }: { path: string; table: string; rows: string[][] }) =>
      api.removeItems(path, table, rows),
    onSuccess: (jobs) => onStarted(queryClient, jobs),
    onError: (error) => toast.error(`Nothing was queued: ${error.message}`),
  })
}

/** Starts the `remove_all` command of an items table of a cache. */
export function useRemoveAllItems() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ path, table }: { path: string; table: string }) =>
      api.removeAllItems(path, table),
    onSuccess: (job) => onStarted(queryClient, [job]),
    onError: (error) => toast.error(`Nothing was queued: ${error.message}`),
  })
}

export function useCancelJob() {
  return useMutation({
    mutationFn: (id: number) => api.cancelJob(id),
    onError: (error) => toast.error(`The job did not stop: ${error.message}`),
  })
}
