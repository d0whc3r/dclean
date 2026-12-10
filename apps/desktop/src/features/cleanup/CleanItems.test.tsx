// @vitest-environment happy-dom
import type { Candidate, Job, JobRequest } from '@dclean/api'
import { Toaster } from '@dclean/ui/components/sonner'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { useCleanItems } from './clean-actions'

const api = vi.hoisted(() => ({
  startJobs: vi.fn<(items: JobRequest[]) => Promise<Job[]>>(),
  listJobs: vi.fn<() => Promise<Job[]>>(),
}))
vi.mock('@dclean/api', () => ({ api }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function candidate(path: string, cleanCmd: string | null): Candidate {
  // The hook reads only `path` and `clean_cmd`.
  // oxlint-disable-next-line typescript/no-unsafe-type-assertion
  return { path, clean_cmd: cleanCmd } as Candidate
}

function job(id: number, path: string, state: Job['state']): Job {
  return { id, path, action: 'command', state, freed_bytes: 0, output: [] }
}

const onQueued = vi.fn<(paths: string[]) => void>()

function Harness({ items, action }: { items: Candidate[]; action: 'command' | 'trash' }) {
  const { cleanItems } = useCleanItems(onQueued)
  return (
    <>
      <button type="button" onClick={() => cleanItems(items, action)}>
        Clean
      </button>
      <Toaster />
    </>
  )
}

async function run(items: Candidate[], action: 'command' | 'trash') {
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  act(() => {
    root.render(
      <QueryClientProvider client={new QueryClient()}>
        <Harness items={items} action={action} />
      </QueryClientProvider>,
    )
  })
  await act(async () => {
    document.querySelector('button')?.click()
    await new Promise<void>((resolve) => {
      setTimeout(resolve, 20)
    })
  })
  return () => act(() => root.unmount())
}

const text = () => document.body.textContent ?? ''

afterEach(() => {
  vi.resetAllMocks()
  document.body.innerHTML = ''
})

describe('cleanItems', () => {
  it('queues only the items with a clean command and says what stayed selected', async () => {
    api.startJobs.mockResolvedValue([job(1, '/p/a/target', 'queued')])
    const unmount = await run(
      [candidate('/p/a/target', 'cargo clean'), candidate('/p/b/dist', null)],
      'command',
    )
    expect(api.startJobs).toHaveBeenCalledWith([{ path: '/p/a/target', action: 'command' }])
    expect(text()).toContain('Running clean commands for 1 item; 1 without a clean command')
    unmount()
    expect(onQueued).toHaveBeenCalledWith(['/p/a/target'])
  })

  it('queues nothing when no item has a clean command', async () => {
    const unmount = await run([candidate('/p/b/dist', null)], 'command')
    expect(api.startJobs).not.toHaveBeenCalled()
    expect(text()).toContain('None of the selected items have an official clean command.')
    unmount()
  })

  it('keeps a job that the app refused in the selection and counts it', async () => {
    api.startJobs.mockResolvedValue([job(1, '/p/a', 'queued'), job(2, '/p/b', 'failed')])
    const unmount = await run([candidate('/p/a', null), candidate('/p/b', null)], 'trash')
    expect(api.startJobs).toHaveBeenCalledWith([
      { path: '/p/a', action: 'trash' },
      { path: '/p/b', action: 'trash' },
    ])
    expect(onQueued).toHaveBeenCalledWith(['/p/a'])
    expect(text()).toContain('1 item could not be queued and stayed selected.')
    unmount()
  })
})
