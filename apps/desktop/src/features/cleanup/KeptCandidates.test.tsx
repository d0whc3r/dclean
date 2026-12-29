// @vitest-environment happy-dom
import type { Candidate, ExclusionList, Job } from '@dclean/api'
import { QueryClient, QueryClientProvider, useQuery } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { expectGone, expectLive, placeOf, rowWith } from '@/components/data-table/gone-row'
import { endScan } from '@/lib/scan-events'

import { candidatesQuery } from './queries'
import { clearFilters, getRowSelection, setRowSelection } from './view'
import { Workspace } from './Workspace'

const api = vi.hoisted(() => ({
  listCandidates: vi.fn<() => Promise<Candidate[]>>(),
  listJobs: vi.fn<() => Promise<Job[]>>(),
  listExclusions: vi.fn<() => Promise<ExclusionList>>(),
}))
// The inspector and the panels read more than these tests need: the rest never answers.
vi.mock('@dclean/api', () => ({
  api: new Proxy(api, {
    get: (target, name): unknown => Reflect.get(target, name) ?? (() => new Promise(() => {})),
  }),
}))
vi.mock('@tanstack/react-router', async (original) => ({
  ...(await original<object>()),
  Link: 'a',
  useNavigate: () => () => {},
}))

// happy-dom lays out nothing, so the table shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    measureElement: () => {},
    scrollToIndex: () => {},
  }),
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function candidate(name: string, size: number): Candidate {
  const project = `/p/${name}`
  return {
    path: `${project}/node_modules`,
    size,
    logical_bytes: size,
    reclaimable_bytes: size,
    estimated: false,
    size_notes: [],
    rule_id: 'node',
    rule_name: 'Node.js',
    ecosystem: 'js',
    safety: 'safe',
    marker: 'package.json',
    clean_cmd: null,
    docs_url: null,
    items: [],
    restore: 'npm install',
    report_only: false,
    project,
    group: { key: project, name, source: 'marker', checkout: null, reason: null },
    guard: null,
  }
}

function job(path: string, state: Job['state']): Job {
  return { id: 1, path, action: 'trash', state, freed_bytes: 0, error: null, output: [] }
}

const BIG = candidate('big', 3000)
const MID = candidate('mid', 2000)
const LOW = candidate('low', 1000)

let root: Root
let client: QueryClient

function View() {
  const candidates = useQuery(candidatesQuery).data
  return (
    candidates !== undefined && (
      <Workspace
        candidates={candidates}
        linked={null}
        notice={null}
        onClearFilters={clearFilters}
        onExplore={() => {}}
      />
    )
  )
}

/** Waits inside `act` until `check` passes, so the queries settle. */
async function until(check: () => void) {
  await act(() => vi.waitFor(check))
}

/** Reads the lists again, as the app does after a job or an exclusion. */
function reread(candidates: Candidate[]) {
  api.listCandidates.mockResolvedValue(candidates)
  // Some queries of the inspector never answer, so nothing waits for all of them.
  act(() => void client.invalidateQueries())
}

async function groupByProject() {
  const pick = document.querySelector<HTMLElement>('[role="combobox"][aria-label="Group by"]')
  act(() => pick?.click())
  const option = [...document.querySelectorAll<HTMLElement>('[role="option"]')].find((o) =>
    /project/iu.test(o.textContent),
  )
  act(() => option?.click())
  await until(() =>
    expect(document.querySelector('[aria-label="Select all in mid"]')).not.toBeNull(),
  )
}

beforeEach(async () => {
  api.listCandidates.mockResolvedValue([BIG, MID, LOW])
  api.listJobs.mockResolvedValue([])
  api.listExclusions.mockResolvedValue({ epoch: 0, entries: [] })
  client = new QueryClient({ defaultOptions: { queries: { retry: false, staleTime: Infinity } } })
  const host = document.createElement('div')
  document.body.append(host)
  root = createRoot(host)
  act(() =>
    root.render(
      <QueryClientProvider client={client}>
        <View />
      </QueryClientProvider>,
    ),
  )
  await until(() => expectLive(rowWith(LOW.path)))
})

afterEach(() => {
  act(() => root.unmount())
  document.body.replaceChildren()
  act(() => setRowSelection({}))
})

describe.each([
  ['flat', () => Promise.resolve()],
  ['grouped by project', groupByProject],
])('the candidates, %s', (_name, arrange) => {
  it('keeps a cleaned row in its place, disabled', async () => {
    await arrange()
    const place = placeOf(LOW.path)
    api.listJobs.mockResolvedValue([job(MID.path, 'done')])
    reread([BIG, LOW])
    await until(() => expectGone(rowWith(MID.path), 'In the Trash'))

    expect(placeOf(LOW.path)).toBe(place)
    expectLive(rowWith(LOW.path))
  })

  it.each([
    ['ignore', 'Ignored'],
    ['protect', 'Protected'],
  ] as const)('keeps a row that the user chose to %s, and says so', async (kind, note) => {
    await arrange()
    const place = placeOf(LOW.path)
    api.listExclusions.mockResolvedValue({
      epoch: 1,
      entries: [
        { path: MID.path, kind, recursive: kind === 'protect', state: 'present', covered_by: null },
      ],
    })
    reread([BIG, LOW])
    await until(() => expectGone(rowWith(MID.path), note))

    expect(placeOf(LOW.path)).toBe(place)
  })

  it('leaves the row of a failed job active, and makes a row that Undo brings back active', async () => {
    await arrange()
    api.listJobs.mockResolvedValue([job(MID.path, 'failed')])
    reread([BIG, MID, LOW])
    await until(() => expect(rowWith(MID.path).textContent).toContain('Failed'))
    expectLive(rowWith(MID.path))

    reread([BIG, LOW])
    await until(() => expectGone(rowWith(MID.path), 'No longer in this list'))
    reread([BIG, MID, LOW])
    await until(() => expectLive(rowWith(MID.path)))
  })

  it('drops the gone rows when a new scan ends', async () => {
    await arrange()
    reread([BIG, LOW])
    await until(() => expectGone(rowWith(MID.path), 'No longer in this list'))
    act(() =>
      endScan(client, {
        version: '0.6.1',
        root: '/p',
        scanning: false,
        summary: null,
        error: null,
        outcome: 'finished',
        imported: null,
        grafted: null,
      }),
    )
    await until(() => expect(document.body.textContent).not.toContain(MID.path))
    expectLive(rowWith(LOW.path))
  })
})

it('selects no gone row, and does not move the inspector to the next one', async () => {
  reread([MID, LOW])
  await until(() => expectGone(rowWith(BIG.path), 'No longer in this list'))
  expect(document.body.textContent).toContain('Select a row to see what it is')

  const all = document.querySelector<HTMLElement>('[role="columnheader"] [role="checkbox"]')
  act(() => all?.click())
  expect(getRowSelection()).toEqual({ [MID.path]: true, [LOW.path]: true })
})
