import { api, type Candidate, type ExcludeKind, type JobAction, type JobRequest } from '@dclean/api'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'

import { splitPath } from '@/lib/format'
import { useStartJobs } from '@/lib/job-queries'

import { deselect } from './view'

/**
 * Builds job requests for `items` preferring each candidate's official `clean_cmd` when present,
 * falling back to `fallback` for items without a clean command.
 */
export function buildPreferCommandRequests(
  items: readonly Candidate[],
  fallback: Exclude<JobAction, 'command'> = 'trash',
): JobRequest[] {
  return items.map((candidate) => ({
    path: candidate.path,
    action: candidate.clean_cmd === null ? fallback : 'command',
  }))
}

/** Queues the cleanup of items as jobs, and takes the queued paths out of the selection. */
export function useCleanItems() {
  const start = useStartJobs()

  function queueRequests(requests: JobRequest[]) {
    if (requests.length === 0) {
      return
    }
    start.mutate(requests, {
      onSuccess: (jobs) => {
        deselect(jobs.filter((job) => job.state !== 'failed').map((job) => job.path))
        const failed = jobs.filter((job) => job.state === 'failed')
        if (failed.length > 0) {
          toast(
            `${failed.length} ${failed.length === 1 ? 'item' : 'items'} could not be queued and stayed selected.`,
          )
        }
      },
    })
  }

  function cleanItems(items: Candidate[], action: JobAction) {
    if (action === 'command') {
      const runnable = items.filter((candidate) => candidate.clean_cmd !== null)
      const skipped = items.length - runnable.length
      if (runnable.length === 0) {
        toast('None of the selected items have an official clean command.')
        return
      }
      if (skipped > 0) {
        toast(
          `Running clean commands for ${runnable.length} ${runnable.length === 1 ? 'item' : 'items'}; ${skipped} without a clean command stayed selected.`,
        )
      }
      queueRequests(runnable.map((candidate) => ({ path: candidate.path, action: 'command' })))
      return
    }
    queueRequests(items.map((candidate) => ({ path: candidate.path, action })))
  }

  function cleanPreferCommand(
    items: Candidate[],
    fallback: Exclude<JobAction, 'command'> = 'trash',
  ) {
    queueRequests(buildPreferCommandRequests(items, fallback))
  }

  return { cleanItems, cleanPreferCommand, queueing: start.isPending }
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

/** Adds multiple paths to `ignored` or `protected` in config.toml and clears them from selection. */
export function useBulkExclude() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: async ({
      paths,
      kind,
    }: {
      paths: string[]
      kind: ExcludeKind
      deselectPaths?: string[]
    }) => {
      const unique = [...new Set(paths)]
      await Promise.all(unique.map((path) => api.excludePath(path, kind)))
      return unique.length
    },
    onSuccess: (count, { kind, paths, deselectPaths }) => {
      deselect(deselectPaths ?? paths)
      const noun = kind === 'ignore' ? 'folder' : 'project'
      const verb = kind === 'ignore' ? 'Ignored' : 'Protected'
      const plural = count === 1 ? noun : `${noun}s`
      toast(`${verb} ${count} ${plural}.`)
    },
    onError: (error) => toast(`The config did not change: ${error.message}`),
    onSettled: () => queryClient.invalidateQueries(),
  })
}
