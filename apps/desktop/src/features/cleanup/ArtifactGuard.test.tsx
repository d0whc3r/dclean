// @vitest-environment happy-dom
import type { Candidate, Guard } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import type { DataTableModel } from '@/components/data-table/useDataTable'

import { ArtifactGuard } from './ArtifactGuard'
import {
  applySelectionPreset,
  buildGroups,
  groupCheckState,
  toggleGroupSelection,
  xcodeRefusal,
} from './grouping'
import { useCandidateTable } from './use-candidate-table'
import { getRowSelection, setRowSelection } from './view'

vi.mock('@dclean/api', () => ({ api: { listCandidates: () => Promise.resolve([]) } }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function candidate(path: string, guard: Guard | null): Candidate {
  return {
    path,
    size: 100,
    logical_bytes: 100,
    reclaimable_bytes: 100,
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
    project: path.replace(/\/[^/]+$/u, ''),
    group: {
      key: path.replace(/\/[^/]+$/u, ''),
      name: '',
      source: 'marker',
      checkout: null,
      reason: null,
    },
    guard,
  }
}

const TRACKED: Guard = {
  kind: 'tracked',
  count: 12,
  examples: ['web/node_modules/a.js', 'web/node_modules/b.js'],
}
const BUSY: Guard = { kind: 'busy', tool: 'cargo', scope: '/p/crate/target/debug/.cargo-lock' }
const UNKNOWN: Guard = { kind: 'unknown', reason: 'not in a Git repository' }

const ITEMS = [
  candidate('/p/web/node_modules', TRACKED),
  candidate('/p/crate/target', BUSY),
  candidate('/p/tmp/node_modules', UNKNOWN),
  candidate('/p/api/node_modules', { kind: 'clear' }),
  candidate('/p/cache', null),
]
const SELECTABLE = { '/p/api/node_modules': true, '/p/cache': true }

function refusal(guard: Guard) {
  return xcodeRefusal(candidate('/x', guard))
}

function show(guard: Guard) {
  return mount(<ArtifactGuard guard={guard} />).textContent
}

function mount(node: React.ReactNode) {
  const host = document.createElement('div')
  document.body.append(host)
  act(() => {
    createRoot(host).render(
      <QueryClientProvider client={new QueryClient()}>{node}</QueryClientProvider>,
    )
  })
  return host
}

afterEach(() => {
  document.body.innerHTML = ''
  setRowSelection({})
})

describe('ArtifactGuard', () => {
  it('shows the tracked count with examples, the busy tool, and the unknown reason', () => {
    const tracked = mount(<ArtifactGuard guard={TRACKED} />).textContent
    const busy = mount(<ArtifactGuard guard={BUSY} />).textContent
    const unknown = mount(<ArtifactGuard guard={UNKNOWN} />).textContent
    const clear = mount(<ArtifactGuard guard={{ kind: 'clear' }} />).textContent

    expect(tracked).toContain('Git tracks 12 files in this folder')
    expect(tracked).toContain('web/node_modules/a.js')
    expect(tracked).toContain('web/node_modules/b.js')
    expect(busy).toContain('cargo is using this folder now')
    expect(busy).toContain('/p/crate/target/debug/.cargo-lock')
    expect(unknown).toContain('dclean could not check this folder: not in a Git repository')
    expect(clear).toBe('')
  })

  it('shows the Xcode version that dclean keeps, an older one, and an archive with its build', () => {
    const device = { kind: 'device_support', family: 'iOS' } as const

    expect(show({ ...device, version: '17.4', newest: true })).toContain(
      'iOS 17.4 is the newest iOS DeviceSupport version. dclean keeps it',
    )
    expect(show({ ...device, version: '16.4', newest: false })).toContain('you can clean it here')
    expect(show({ ...device, version: null, newest: false })).toContain('It only reports')
    const archive = show({
      kind: 'archive',
      name: 'Shop',
      version: '2.1',
      build: '45',
      date: '2026-03-01',
    })
    expect(archive).toContain('dSYMs')
    expect(archive).toContain('Shop 2.1 (45) 2026-03-01')
  })

  it('refuses to clean an archive and a kept or unread DeviceSupport version', () => {
    const device = { kind: 'device_support', family: 'iOS' } as const

    expect(refusal({ ...device, version: '17.4', newest: true })).toContain('keeps the newest iOS')
    expect(refusal({ ...device, version: null, newest: false })).toContain('only reports')
    expect(
      refusal({ kind: 'archive', name: null, version: null, build: null, date: null }),
    ).toContain('dSYMs')
    expect(refusal({ ...device, version: '16.4', newest: false })).toBeNull()
    expect(refusal(TRACKED)).toBeNull()
  })

  it('keeps tracked, busy, and unknown candidates out of every bulk selection', () => {
    const stale = new Map(ITEMS.map((item) => [item.project ?? '', 90]))
    for (const preset of ['visible', 'safe', 'stale', 'invert'] as const) {
      expect(applySelectionPreset(preset, ITEMS, {}, stale)).toEqual(SELECTABLE)
    }

    const [group] = buildGroups(ITEMS, 'ecosystem')
    const once = toggleGroupSelection(group, {})
    expect(once).toEqual(SELECTABLE)
    expect(groupCheckState(group, once)).toBe('checked')
    expect(toggleGroupSelection(group, once)).toEqual({})
  })

  it('keeps them out of "Select all shown" in the table', () => {
    let model: DataTableModel<Candidate> | undefined
    function Table() {
      model = useCandidateTable(ITEMS, () => {}, '', new Map())
      return null
    }
    mount(<Table />)
    act(() => model?.table.toggleAllPageRowsSelected(true))

    expect(getRowSelection()).toEqual(SELECTABLE)
  })
})
