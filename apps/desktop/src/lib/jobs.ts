// The pure logic of the cleanup jobs (docs/api.md, `start_jobs` and `job_updated`): the state of a
// row, the text of the toast of a job, and the queries that a job changes when it ends.
import type { Candidate, Job, JobAction, JobState } from '@dclean/api'
import type { QueryKey } from '@tanstack/react-query'

import { formatBytes } from './format.ts'

export function isEnded(state: JobState): boolean {
  return state === 'done' || state === 'failed' || state === 'cancelled'
}

/** True while a job waits or runs. */
export function isActive(job: Job | undefined): boolean {
  return job !== undefined && !isEnded(job.state)
}

/** A queued job, or a running clean command, can stop; a running trash or delete cannot. */
export function canCancel(job: Job): boolean {
  return job.state === 'queued' || (job.state === 'running' && job.action === 'command')
}

/** The folder and its parent, such as `app/node_modules`: many jobs clean folders of one name. */
export function shortPath(path: string): string {
  return path.split('/').filter(Boolean).slice(-2).join('/')
}

/** The list with `job` in place of the job with its id, or added at the end. */
export function upsertJob(jobs: readonly Job[], job: Job): Job[] {
  const index = jobs.findIndex((known) => known.id === job.id)
  return index === -1 ? [...jobs, job] : jobs.with(index, job)
}

/** The newest job of each path. Job ids grow, so a later job wins. */
export function latestByPath(jobs: readonly Job[]): Map<string, Job> {
  const byPath = new Map<string, Job>()
  for (const job of jobs) {
    const known = byPath.get(job.path)
    if (known === undefined || known.id < job.id) {
      byPath.set(job.path, job)
    }
  }
  return byPath
}

export type RowJobTone = 'busy' | 'done' | 'failed' | 'muted'

/** What a table row shows for its newest job. */
export interface RowJob {
  label: string
  tone: RowJobTone
  /** The reason of a failed job, for the tooltip and the accessible name. */
  detail: string | null
}

const ACTION_LABEL: Record<JobAction, string> = {
  trash: 'Trashing',
  delete: 'Deleting',
  command: 'Running',
  uninstall: 'Uninstalling',
  empty_trash: 'Emptying',
  duplicate: 'Trashing',
  entry: 'Trashing',
}

const TRASH_ACTIONS: ReadonlySet<JobAction> = new Set(['trash', 'uninstall', 'duplicate', 'entry'])

/** Whether a job of `action` moves its path to the Trash, so its bytes leave the disk later. */
function movesToTrash(action: JobAction): boolean {
  return TRASH_ACTIONS.has(action)
}

/** The decoration of a row for its newest job, or null for a row without a job. */
export function rowJob(job: Job | undefined): RowJob | null {
  if (job === undefined) {
    return null
  }
  switch (job.state) {
    case 'queued':
      return { label: 'Queued', tone: 'busy', detail: null }
    case 'running':
      return { label: ACTION_LABEL[job.action], tone: 'busy', detail: null }
    case 'done':
      return {
        label: movesToTrash(job.action) ? 'In the Trash' : 'Cleaned',
        tone: 'done',
        detail: null,
      }
    case 'failed':
      return { label: 'Failed', tone: 'failed', detail: job.error ?? 'no reason given' }
    case 'cancelled':
      return { label: 'Cancelled', tone: 'muted', detail: null }
  }
}

/** The text of the toast of a job, for each of its states. */
export function jobMessage(job: Job): string {
  const name = shortPath(job.path)
  const freed = formatBytes(job.freed_bytes)
  switch (job.state) {
    case 'queued':
      return `${name} waits for a free slot.`
    case 'running':
      return job.action === 'command'
        ? `Running the clean command of ${name}.`
        : `Cleaning ${name}.`
    case 'done':
      if (movesToTrash(job.action)) {
        return `Moved ${name} to the Trash. Empty the Trash to free ${freed}.`
      }
      if (job.action === 'empty_trash') {
        return `Emptied the Trash, ${freed} freed.`
      }
      return job.action === 'delete'
        ? `Deleted ${name}, ${freed} freed.`
        : `Cleaned ${name}, ${freed} freed.`
    case 'failed':
      return `${name} was not cleaned: ${job.error ?? 'no reason given'}.`
    case 'cancelled':
      return `Cancelled the cleanup of ${name}.`
  }
}

/** The queries that show the size of a candidate, a cache, or a folder of the scan. */
export const SIZE_QUERIES: QueryKey[] = [
  ['candidates'],
  ['caches'],
  ['children'],
  ['entry-at'],
  ['folder'],
  ['measure-selection'],
]

/**
 * The queries that a job changed when it ended: the scan state, the found counts of the rules, the
 * history, the disk, and the Trash. The `state_updated` event of a cleanup reads the sizes again
 * (`SIZE_QUERIES`). A job that never ran, because the app refused it or it left the queue, changed
 * nothing.
 */
export function jobInvalidations(job: Job, ran: boolean): QueryKey[] {
  if (!isEnded(job.state) || !ran) {
    return []
  }
  if (job.action === 'uninstall') {
    return [['state'], ['apps'], ['history'], ['disk'], ['trash']]
  }
  if (job.action === 'duplicate') {
    return [['history'], ['disk'], ['trash']]
  }
  if (job.action === 'empty_trash') {
    return [['state'], ['history'], ['disk'], ['trash']]
  }
  return [['state'], ['rules'], ['history'], ['disk'], ['trash']]
}

export interface SessionJobTotals {
  activeJobs: number
  reclaimingBytes: number
  freedBytes: number
  trashedBytes: number
}

/**
 * Summarizes active and ended jobs in this session: bytes currently being reclaimed by queued or
 * running jobs, bytes freed immediately (delete or clean command), and bytes moved to the Trash
 * (pending emptying).
 */
export function sessionJobTotals(
  jobs: readonly Job[],
  candidates: readonly Pick<Candidate, 'path' | 'size'>[],
  caches: readonly Pick<Candidate, 'path' | 'size'>[],
): SessionJobTotals {
  const sizeByPath = new Map<string, number>()
  for (const item of candidates) {
    sizeByPath.set(item.path, item.size)
  }
  for (const item of caches) {
    sizeByPath.set(item.path, item.size)
  }
  let activeJobs = 0
  let reclaimingBytes = 0
  let freedBytes = 0
  let trashedBytes = 0
  for (const job of jobs) {
    if (isActive(job)) {
      activeJobs += 1
      reclaimingBytes += sizeByPath.get(job.path) ?? 0
    } else if (isEnded(job.state) && job.freed_bytes > 0) {
      if (movesToTrash(job.action)) {
        trashedBytes += job.freed_bytes
      } else {
        freedBytes += job.freed_bytes
      }
    }
  }
  return { activeJobs, reclaimingBytes, freedBytes, trashedBytes }
}
