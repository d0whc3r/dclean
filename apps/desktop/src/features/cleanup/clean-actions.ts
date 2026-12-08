import {
  api,
  type Candidate,
  type ExcludeKind,
  type ExclusionChange,
  type JobAction,
  type JobRequest,
} from '@dclean/api'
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

function listName(kind: ExcludeKind): string {
  return kind === 'ignore' ? 'ignored' : 'protected'
}

function count(n: number, kind: ExcludeKind): string {
  const noun = kind === 'ignore' ? 'folder' : 'project'
  return n === 1 ? `1 ${noun}` : `${n} ${noun}s`
}

/**
 * Puts back the protected and ignored paths from before `change`, when no exclusion changed after
 * it, and shows `done(change)`. It refreshes every query, so each view shows the paths.
 */
export function useUndoExclusion(done: (change: ExclusionChange) => string) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (change: ExclusionChange) => api.undoExclusions(change),
    onSuccess: (_result, change) => toast(done(change)),
    onError: (error) => toast(`Undo did not run: ${error.message}`),
    onSettled: () => queryClient.invalidateQueries(),
  })
}

/** Shows `text` with an Undo of the paths that `change` added, when it added any. */
function useExclusionToast() {
  const undo = useUndoExclusion(
    ({ added, kind }) =>
      `Undone: ${count(added.length, kind)} ${added.length === 1 ? 'is' : 'are'} no longer ${listName(kind)}. A rescan shows their candidates again.`,
  )
  return (text: string, change: ExclusionChange) =>
    toast(
      text,
      change.added.length === 0
        ? undefined
        : { action: { label: 'Undo', onClick: () => undo.mutate(change) } },
    )
}

/** Adds a path to `ignored` or `protected` in config.toml. */
export function useExclude() {
  const queryClient = useQueryClient()
  const show = useExclusionToast()
  return useMutation({
    mutationFn: ({ path, kind }: { path: string; kind: ExcludeKind }) =>
      api.excludePaths([path], kind),
    onSuccess: (change, { path, kind }) => {
      const { name } = splitPath(path)
      if (change.added.length === 0) {
        show(`${name} is already ${listName(kind)}.`, change)
      } else {
        show(
          kind === 'ignore'
            ? `dclean will not propose ${name} again.`
            : `dclean keeps ${name} out of every scan.`,
          change,
        )
      }
    },
    onError: (error) => toast(`The config did not change: ${error.message}`),
    onSettled: () => queryClient.invalidateQueries(),
  })
}

/** Adds multiple paths to `ignored` or `protected` in config.toml and clears them from selection. */
export function useBulkExclude() {
  const queryClient = useQueryClient()
  const show = useExclusionToast()
  return useMutation({
    mutationFn: ({
      paths,
      kind,
    }: {
      paths: string[]
      kind: ExcludeKind
      deselectPaths?: string[]
    }) => api.excludePaths([...new Set(paths)], kind),
    onSuccess: (change, { kind, paths, deselectPaths }) => {
      deselect(deselectPaths ?? paths)
      const verb = kind === 'ignore' ? 'Ignored' : 'Protected'
      const listed = new Set(paths).size - change.added.length
      const was = listed === 1 ? 'was' : 'were'
      const already = `${count(listed, kind)} ${was} already ${listName(kind)}.`
      const done = `${verb} ${count(change.added.length, kind)}.`
      if (change.added.length === 0) {
        show(already, change)
      } else {
        show(listed === 0 ? done : `${done} ${already}`, change)
      }
    },
    onError: (error) => toast(`The config did not change: ${error.message}`),
    onSettled: () => queryClient.invalidateQueries(),
  })
}
