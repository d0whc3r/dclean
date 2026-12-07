import { api, type Candidate, type ExcludeKind, type JobAction } from '@dclean/api'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { splitPath } from '@/lib/format'
import { useStartJobs } from '@/lib/job-queries'

import { deselect } from './view'

/** Queues the cleanup of items as jobs, and takes the queued paths out of the selection. */
export function useCleanItems() {
  const start = useStartJobs()
  function cleanItems(items: Candidate[], action: JobAction) {
    start.mutate(
      items.map((candidate) => ({ path: candidate.path, action })),
      {
        onSuccess: (jobs) =>
          deselect(jobs.filter((job) => job.state !== 'failed').map((job) => job.path)),
      },
    )
  }
  return { cleanItems, queueing: start.isPending }
}

/** Adds a path to `ignored` or `protected` in config.toml. */
export function useExclude() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ path, kind }: { path: string; kind: ExcludeKind }) =>
      api.excludePath(path, kind),
    onSuccess: (_result, { path, kind }) =>
      toast(
        kind === 'ignore'
          ? `dclean will not propose ${splitPath(path).name} again.`
          : `dclean keeps ${splitPath(path).name} out of every scan.`,
      ),
    onError: (error) => toast(`The config did not change: ${error.message}`),
    onSettled: () => queryClient.invalidateQueries(),
  })
}
