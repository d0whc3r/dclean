// The pure logic of the cleanup jobs (docs/api.md, `start_jobs` and `job_updated`): the state of a
// row, the text of the toast of a job, and the queries that a job changes when it ends.
import type { Job, JobAction, JobState } from '@dclean/api'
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
        label: job.action === 'trash' || job.action === 'uninstall' ? 'In the Trash' : 'Cleaned',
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
      if (job.action === 'trash' || job.action === 'uninstall') {
        return `Moved ${name} to the Trash. Empty the Trash to free ${freed}.`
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

/**
 * The queries that a job changed when it ended: its list (the tool caches, the candidates, or the
 * apps and their plans), the found counts of the rules, the history, and the disk. A job that never
 * ran, because the app refused it or it left the queue, changed nothing.
 */
export function jobInvalidations(job: Job, ran: boolean, isCache: boolean): QueryKey[] {
  if (!isEnded(job.state) || !ran) {
    return []
  }
  if (job.action === 'uninstall') {
    return [['apps'], ['history'], ['disk']]
  }
  return [[isCache ? 'caches' : 'candidates'], ['rules'], ['history'], ['disk']]
}
