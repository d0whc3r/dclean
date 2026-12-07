import type { Job } from '@dclean/api'
import { describe, expect, it } from 'vitest'

import { appsQuery } from '@/features/apps/queries'
import { cachesQuery } from '@/features/caches/queries'
import { candidatesQuery } from '@/features/cleanup/queries'
import { historyQuery } from '@/features/history/queries'
import { DISK_QUERY_PREFIX, diskQuery, trashQuery } from '@/features/overview/queries'
import { rulesQuery } from '@/features/rules/queries'
import { stateQuery } from '@/lib/section-queries'

import {
  jobInvalidations,
  jobMessage,
  latestByPath,
  rowJob,
  sessionJobTotals,
  upsertJob,
} from './jobs'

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
  it('reads again the state, lists, tree, rules, history, disk, and Trash after a job that ran', () => {
    expect(jobInvalidations(job({ state: 'done' }), true)).toEqual([
      ['state'],
      ['candidates'],
      ['caches'],
      ['children'],
      ['rules'],
      ['history'],
      ['disk'],
      ['trash'],
    ])
    expect(jobInvalidations(job({ state: 'failed' }), true)).toContainEqual(['caches'])
    expect(jobInvalidations(job({ state: 'cancelled', action: 'command' }), true)).toHaveLength(8)
  })

  it('names the keys of the real queries', () => {
    const keys = [
      stateQuery.queryKey,
      candidatesQuery.queryKey,
      cachesQuery.queryKey,
      ['children'],
      rulesQuery.queryKey,
      historyQuery.queryKey,
      DISK_QUERY_PREFIX,
      trashQuery.queryKey,
    ]
    expect(jobInvalidations(job({ state: 'done' }), true)).toEqual(keys)
    expect(diskQuery('/root').queryKey[0]).toBe(DISK_QUERY_PREFIX[0])
  })

  it('reads the state, apps, history, and disk again after an uninstall job', () => {
    const uninstall = job({ path: '/Applications/A.app', action: 'uninstall', state: 'done' })
    expect(jobInvalidations(uninstall, true)).toEqual([
      stateQuery.queryKey,
      appsQuery.queryKey,
      historyQuery.queryKey,
      DISK_QUERY_PREFIX,
      trashQuery.queryKey,
    ])
  })

  it('reads the state, history, disk, and Trash again after an empty-trash job', () => {
    const empty = job({ path: '/home/u/.Trash', action: 'empty_trash', state: 'done' })
    expect(jobInvalidations(empty, true)).toEqual([
      stateQuery.queryKey,
      historyQuery.queryKey,
      DISK_QUERY_PREFIX,
      trashQuery.queryKey,
    ])
    expect(jobMessage({ ...empty, freed_bytes: 2048 })).toBe('Emptied the Trash, 2.0 KiB freed.')
  })

  it('reads nothing again for a job that never ran or has not ended', () => {
    expect(jobInvalidations(job({ state: 'failed', error: 'overlaps' }), false)).toEqual([])
    expect(jobInvalidations(job({ state: 'cancelled' }), false)).toEqual([])
    expect(jobInvalidations(job({ state: 'running' }), true)).toEqual([])
  })
})

describe('sessionJobTotals', () => {
  it('separates active reclaiming bytes, immediate freed bytes, and bytes pending in Trash', () => {
    const jobs: Job[] = [
      job({ id: 1, path: '/p/a/node_modules', action: 'trash', state: 'done', freed_bytes: 1000 }),
      job({ id: 2, path: '/p/b/target', action: 'delete', state: 'done', freed_bytes: 2000 }),
      job({ id: 3, path: '/p/c/target', action: 'command', state: 'done', freed_bytes: 3000 }),
      job({
        id: 4,
        path: '/Applications/Foo.app',
        action: 'uninstall',
        state: 'done',
        freed_bytes: 4000,
      }),
      job({ id: 5, path: '/p/d/node_modules', action: 'trash', state: 'running', freed_bytes: 0 }),
      job({ id: 6, path: '/home/.cache/npm', action: 'delete', state: 'queued', freed_bytes: 0 }),
      job({ id: 7, path: '/p/e/target', action: 'delete', state: 'failed', freed_bytes: 0 }),
    ]
    const candidates = [{ path: '/p/d/node_modules', size: 5000 }]
    const caches = [{ path: '/home/.cache/npm', size: 6000 }]

    expect(sessionJobTotals(jobs, candidates, caches)).toEqual({
      activeJobs: 2,
      reclaimingBytes: 11_000,
      freedBytes: 5000,
      trashedBytes: 5000,
    })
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
