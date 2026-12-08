// @vitest-environment happy-dom
import type { InstalledApp, PartialReason, PlanItem } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { PlanTable } from './PlanTable'

vi.mock('@dclean/api', () => ({ api: { startJobs: vi.fn() } }))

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

const ITEM: PlanItem = {
  path: '/Applications/A.app',
  size: 1024,
  confidence: 'high',
  needs_root: false,
  dev: 1,
  ino: 1,
  partial: null,
}

function app(scope: InstalledApp['scope']): InstalledApp {
  return {
    id: 'com.example.a',
    name: 'A',
    version: null,
    path: '/Applications/A.app',
    source: 'bundle',
    package: null,
    scope,
  }
}

let container: HTMLDivElement

function render(
  scope: InstalledApp['scope'],
  running: boolean,
  items: PlanItem[] = [ITEM],
  unreadableDirs: PartialReason[] = [],
) {
  container = document.createElement('div')
  document.body.append(container)
  act(() => {
    createRoot(container).render(
      <QueryClientProvider client={new QueryClient()}>
        <PlanTable
          app={app(scope)}
          items={items}
          command={null}
          running={running}
          unreadableDirs={unreadableDirs}
        />
      </QueryClientProvider>,
    )
  })
}

function uninstall() {
  return [...container.querySelectorAll('button')].find((b) => b.textContent === 'Uninstall')
}

afterEach(() => container.remove())

describe('PlanTable', () => {
  it('protects a system app: a note and a disabled Uninstall', () => {
    render('system', false)
    expect(container.textContent).toContain('A is protected')
    expect(uninstall()?.disabled).toBe(true)
  })

  it('warns when the app is running and keeps Uninstall', () => {
    render('user', true)
    expect(container.textContent).toContain('A is running')
    expect(uninstall()?.disabled).toBe(false)
  })

  it('shows the reason next to the leftover that cannot be read, with the next step', () => {
    const leftover: PlanItem = {
      ...ITEM,
      path: '/u/Library/Caches/com.example.a',
      partial: { path: '/u/Library/Caches/com.example.a/Data', reason: 'denied', more: 1 },
    }
    render('user', false, [ITEM, leftover])
    const rows = [...container.querySelectorAll('[role="row"]')]
    const row = rows.find((r) => r.textContent?.includes('com.example.a/') ?? false)
    expect(row?.textContent).toContain(
      'Size is at least this: dclean cannot read /u/Library/Caches/com.example.a/Data (permission denied) and 1 more.',
    )
    expect(row?.textContent).toContain('give dclean Full Disk Access')
    const first = rows.find((r) => r.textContent?.includes('/Applications/A.app') ?? false)
    expect(first?.textContent).not.toContain('at least')
  })

  it('names a leftover folder that cannot be listed', () => {
    render('user', false, [ITEM], [{ path: '/u/Library/Containers', reason: 'denied', more: 0 }])
    expect(container.textContent).toContain(
      'The plan can miss leftovers: dclean cannot read /u/Library/Containers (permission denied).',
    )
  })

  it('gives no Full Disk Access step when the cause is not a permission', () => {
    const leftover: PlanItem = {
      ...ITEM,
      path: '/u/Library/Caches/com.example.a',
      partial: { path: '/u/Library/Caches/com.example.a', reason: 'error', more: 0 },
    }
    render('user', false, [leftover])
    expect(container.textContent).toContain('(read error)')
    expect(container.textContent).not.toContain('Full Disk Access')
  })
})
