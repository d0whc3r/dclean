import type { Job } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import { appsQuery } from '@/features/apps/queries'
import { cachesQuery } from '@/features/caches/queries'
import { candidatesQuery } from '@/features/cleanup/queries'
import { historyQuery } from '@/features/history/queries'
import { diskQuery } from '@/features/overview/queries'
import { rulesQuery } from '@/features/rules/queries'

import { jobInvalidations, jobMessage, latestByPath, rowJob, upsertJob } from './jobs'

function job(patch: Partial<Job> = {}): Job {
  return {
    id: 1,
    path: '/p/app/node_modules',
    action: 'trash',
    state: 'queued',
    freed_bytes: 0,
    error: null,
    output: [],
    ...patch,
  }
}

describe('row decoration', () => {
  it('shows a busy state while the job waits or runs', () => {
    expect(rowJob(job())).toEqual({ label: 'Queued', tone: 'busy', detail: null })
    expect(rowJob(job({ state: 'running', action: 'command' }))?.label).toBe('Running')
    expect(rowJob(job({ state: 'running' }))?.tone).toBe('busy')
  })

  it('shows the end of the job, with the error of a failure', () => {
    expect(rowJob(job({ state: 'done' }))).toEqual({
      label: 'In the Trash',
      tone: 'done',
      detail: null,
    })
    expect(rowJob(job({ state: 'done', action: 'delete' }))?.label).toBe('Cleaned')
    expect(rowJob(job({ state: 'failed', error: 'busy' }))).toEqual({
      label: 'Failed',
      tone: 'failed',
      detail: 'busy',
    })
    expect(rowJob(job({ state: 'cancelled' }))?.tone).toBe('muted')
    expect(rowJob(latestByPath([]).get('/none'))).toBeNull()
  })

  it('takes the newest job of a path, and replaces a job by its id', () => {
    const old = job({ id: 1, state: 'failed' })
    const fresh = job({ id: 2, state: 'running' })
    expect(latestByPath([fresh, old]).get(old.path)).toBe(fresh)
    expect(upsertJob([old], { ...old, state: 'done' })).toEqual([{ ...old, state: 'done' }])
    expect(upsertJob([old], fresh)).toEqual([old, fresh])
  })
})

describe('invalidation', () => {
  it('reads again the list, the rules, the history, and the disk after a job that ran', () => {
    expect(jobInvalidations(job({ state: 'done' }), true, false)).toEqual([
      ['candidates'],
      ['rules'],
      ['history'],
      ['disk'],
    ])
    expect(jobInvalidations(job({ state: 'failed' }), true, true)[0]).toEqual(['caches'])
    expect(
      jobInvalidations(job({ state: 'cancelled', action: 'command' }), true, true),
    ).toHaveLength(4)
  })

  it('names the keys of the real queries', () => {
    const keys = [candidatesQuery, rulesQuery, historyQuery, diskQuery].map((q) => q.queryKey)
    expect(jobInvalidations(job({ state: 'done' }), true, false)).toEqual(keys)
    expect(jobInvalidations(job({ state: 'done' }), true, true)[0]).toEqual(cachesQuery.queryKey)
  })

  it('reads the apps and their plans again after an uninstall job', () => {
    const uninstall = job({ path: '/Applications/A.app', action: 'uninstall', state: 'done' })
    expect(jobInvalidations(uninstall, true, false)).toEqual([
      appsQuery.queryKey,
      historyQuery.queryKey,
      diskQuery.queryKey,
    ])
  })

  it('reads nothing again for a job that never ran or has not ended', () => {
    expect(jobInvalidations(job({ state: 'failed', error: 'overlaps' }), false, false)).toEqual([])
    expect(jobInvalidations(job({ state: 'cancelled' }), false, false)).toEqual([])
    expect(jobInvalidations(job({ state: 'running' }), true, false)).toEqual([])
  })
})

describe('message', () => {
  it('says that a Trash move frees the space only when the Trash is emptied', () => {
    expect(jobMessage(job({ state: 'done', freed_bytes: 2048 }))).toBe(
      'Moved app/node_modules to the Trash. Empty the Trash to free 2.0 KiB.',
    )
    expect(
      jobMessage(
        job({ path: '/Applications/A.app', action: 'uninstall', state: 'done', freed_bytes: 2048 }),
      ),
    ).toBe('Moved Applications/A.app to the Trash. Empty the Trash to free 2.0 KiB.')
  })

  it('names the error of a failed job', () => {
    expect(jobMessage(job({ state: 'failed', error: 'not a candidate' }))).toBe(
      'app/node_modules was not cleaned: not a candidate.',
    )
  })
})
