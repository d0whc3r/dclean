// @vitest-environment happy-dom
import type { Candidate, ContainerEngine } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { FlexRender, useTable } from '@tanstack/react-table'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'

import { features } from '@/components/data-table/features'

import { cacheColumns } from './cache-columns'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const api = vi.hoisted(() => ({ listJobs: vi.fn(() => Promise.resolve([])) }))
vi.mock('@dclean/api', () => ({ api }))

const MB = 1_000_000

function cache(path: string, patch: Partial<Candidate> = {}): Candidate {
  return {
    path,
    size: 0,
    logical_bytes: 0,
    reclaimable_bytes: 0,
    estimated: false,
    size_notes: [],
    rule_id: 'docker-system-prune',
    rule_name: 'Docker unused objects',
    ecosystem: 'containers',
    safety: 'safe',
    marker: null,
    clean_cmd: null,
    docs_url: null,
    restore: '',
    items: [],
    report_only: false,
    project: null,
    group: { key: '/', name: '', source: 'folder', checkout: null, reason: null },
    guard: null,
    ...patch,
  }
}

function engine(name: string, patch: Partial<ContainerEngine>): Candidate {
  const guard: ContainerEngine = {
    cli: 'docker',
    name,
    endpoint: `unix:///Users/me/.${name}/docker.sock`,
    state: 'ok',
    categories: [],
    clean_args: [
      '/usr/local/bin/docker',
      '-H',
      `unix:///Users/me/.${name}/docker.sock`,
      'system',
      'prune',
      '--force',
    ],
    ...patch,
  }
  return cache(`docker:${name}`, {
    clean_cmd: guard.clean_args?.join(' ') ?? null,
    guard: { kind: 'container_engine', ...guard },
  })
}

const COLIMA: Candidate = {
  ...engine('colima', {
    categories: [
      { kind: 'images', count: 7, active: 2, size_bytes: 3341 * MB, reclaimable_bytes: 1214 * MB },
      { kind: 'containers', count: 3, active: 1, size_bytes: 0, reclaimable_bytes: 0 },
      { kind: 'volumes', count: 4, active: 1, size_bytes: 503 * MB, reclaimable_bytes: 402 * MB },
      {
        kind: 'build_cache',
        count: 21,
        active: 0,
        size_bytes: 1070 * MB,
        reclaimable_bytes: 1070 * MB,
      },
    ],
  }),
  size: 4914 * MB,
  logical_bytes: 4914 * MB,
  reclaimable_bytes: 2284 * MB,
}
const STOPPED = engine('orbstack', { state: 'unavailable', clean_args: null })
const REMOTE = engine('build-host', {
  state: 'remote',
  endpoint: 'ssh://me@build-host',
  clean_args: null,
})
const FOLDER = cache('/Users/me/.npm/_cacache', {
  rule_id: 'npm',
  rule_name: 'npm cache',
  ecosystem: 'node',
  size: 10 * MB,
  restore: 'npm downloads the packages again.',
})

const COLUMNS = cacheColumns({
  busy: false,
  onTrash: () => {},
  onRun: () => {},
  onExplore: () => {},
  onRemoveItems: () => {},
})

/** The rows of the Tool caches table with its real columns, without the virtual scroll. */
function Rows({ caches }: { caches: Candidate[] }) {
  const table = useTable({ features, columns: COLUMNS, data: caches, getRowId: (c) => c.path })
  return table.getRowModel().rows.map((r) => (
    <div role="row" key={r.id}>
      {r.getAllCells().map((c) => (
        <div key={c.id} data-column={c.column.id}>
          <FlexRender cell={c} />
        </div>
      ))}
    </div>
  ))
}

function render(caches: Candidate[]) {
  const host = document.createElement('div')
  document.body.append(host)
  act(() => {
    createRoot(host).render(
      <QueryClientProvider client={new QueryClient()}>
        <Rows caches={caches} />
      </QueryClientProvider>,
    )
  })
}

function row(path: string): HTMLElement {
  const found = [...document.querySelectorAll<HTMLElement>('[role="row"]')].find((r) =>
    r.textContent.includes(path),
  )
  if (found === undefined) {
    throw new Error(`no row ${path}: ${document.body.textContent}`)
  }
  return found
}

function cell(element: HTMLElement, column: string): string {
  return element.querySelector(`[data-column="${column}"]`)?.textContent ?? ''
}

afterEach(() => {
  document.body.innerHTML = ''
})

it('lists each engine as a cache row with its reclaimable space and the size of each category', () => {
  render([FOLDER, COLIMA, STOPPED, REMOTE])
  const colima = row('docker:colima')

  expect(row('/Users/me/.npm/_cacache').textContent).toContain('npm downloads the packages again.')
  expect(colima.textContent).toContain('Docker unused objects')
  expect(cell(colima, 'size')).toBe('4.6 GiB')
  expect(colima.textContent).toContain('2.1 GiB reclaimable by the engine estimate')
  expect(colima.textContent).toContain(
    'Images 3.1 GiB · Containers 0 B · Volumes 479.7 MiB, never counted · Build cache 1020.4 MiB',
  )
  expect(cell(colima, 'clean')).toBe(
    '/usr/local/bin/docker -H unix:///Users/me/.colima/docker.sock system prune --force',
  )
  const run = colima.querySelector<HTMLButtonElement>('button[aria-label^="Run "]')
  expect(run?.disabled).toBe(false)
})

it('shows the state of an engine that dclean cannot read in place of its size, and no clean command', () => {
  render([STOPPED, REMOTE])
  const stopped = row('docker:orbstack')
  const remote = row('docker:build-host')

  expect(cell(stopped, 'size')).toBe('Stopped')
  expect(stopped.querySelector('[role="status"]')?.textContent).toBe(
    'unix:///Users/me/.orbstack/docker.sock is stopped or refuses access. Start it, then scan again.',
  )
  expect(cell(remote, 'size')).toBe('Remote')
  expect(remote.textContent).toContain('ssh://me@build-host is not on this machine')
  for (const r of [stopped, remote]) {
    expect(r.textContent).not.toContain('0 B')
    expect(cell(r, 'clean')).toBe('Nothing')
    expect(r.querySelector('button')).toBeNull()
  }
})
