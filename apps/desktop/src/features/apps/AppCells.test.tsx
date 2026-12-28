import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
// @vitest-environment happy-dom
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { expectGone, expectLive, placeOf, rowWith } from '@/components/data-table/gone-row'

import { AppName, AppPath, AtLeast } from './AppCells'
import { AppTable } from './AppTable'
import { DEFAULT_APP_FILTER, type AppRow } from './filters'

// happy-dom lays out nothing, so the table shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    measureElement: () => {},
    scrollToIndex: () => {},
  }),
}))

vi.mock('@dclean/api', () => ({
  api: {
    listJobs: () => Promise.resolve([]),
    listExclusions: () => Promise.resolve({ epoch: 0, entries: [] }),
  },
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const APP: AppRow = {
  id: 'com.apple.Maps',
  name: 'Maps',
  version: '3.0',
  path: '/System/Applications/Maps.app',
  source: 'bundle',
  package: null,
  scope: 'system',
  app_bytes: 1,
  leftover_bytes: 1,
  total: 2,
  partial: null,
}

const DENIED = { path: '/u/Library/Caches/com.example', reason: 'denied', more: 0 } as const

let container: HTMLDivElement

const tooltip = () => document.querySelector('[data-slot="tooltip-content"]')

function row(name: string, total: number, partial: AppRow['partial']): AppRow {
  return {
    ...APP,
    id: name,
    name,
    path: `/Applications/${name}.app`,
    scope: 'user',
    app_bytes: total,
    leftover_bytes: 0,
    total,
    partial,
  }
}

function render(node: React.ReactNode) {
  container = document.createElement('div')
  document.body.append(container)
  act(() => {
    createRoot(container).render(node)
  })
}

afterEach(() => {
  container.remove()
  document.body.innerHTML = ''
})

describe('AppName', () => {
  it('shows the name over the version and the kind, and opens the plan', () => {
    const onOpen = vi.fn<(app: AppRow) => void>()
    render(<AppName app={APP} onOpen={onOpen} />)
    const lines = [...container.querySelectorAll('button > span')].map((s) => s.textContent)
    expect(lines).toEqual(['Maps', '3.0 · App bundle'])
    act(() => {
      container.querySelector('button')?.click()
    })
    expect(onOpen).toHaveBeenCalledWith(APP)
  })
})

describe('AppPath', () => {
  it('shows the path, with the full path as its title', () => {
    render(<AppPath path={APP.path} />)
    const span = container.querySelector('span')
    expect(span?.textContent).toBe(APP.path)
    expect(span?.title).toBe(APP.path)
  })
})

describe('AtLeast', () => {
  it('is a muted mark whose accessible name gives the reason and says the size can be larger', () => {
    render(<AtLeast partial={DENIED} />)
    const mark = container.querySelector('button')
    expect(mark?.textContent).toBe('≥')
    expect(mark?.className).toContain('text-muted-foreground')
    expect(mark?.className).not.toMatch(/text-(primary|destructive)/u)
    const name = mark?.getAttribute('aria-label') ?? ''
    expect(name).toContain('cannot read /u/Library/Caches/com.example (permission denied)')
    expect(name).toContain('the real size can be larger')
    expect(name).toContain('Full Disk Access')
  })

  it('opens the reason in a tooltip on keyboard focus', async () => {
    render(<AtLeast partial={{ ...DENIED, reason: 'error', more: 2 }} />)
    expect(tooltip()).toBeNull()

    await act(async () => {
      container.querySelector('button')?.focus()
      await new Promise<void>((resolve) => {
        setTimeout(resolve, 0)
      })
    })

    expect(tooltip()?.textContent).toContain(
      'cannot read /u/Library/Caches/com.example (read error) and 2 more',
    )
    expect(tooltip()?.textContent).not.toContain('Full Disk Access')
  })
})

describe('the Total column', () => {
  it('marks an incomplete size and sorts it by the measured size', () => {
    const rows = [row('Small', 10, null), row('Big', 5000, DENIED), row('Mid', 2000, null)]
    render(
      <QueryClientProvider client={new QueryClient()}>
        <AppTable
          apps={rows}
          measured
          keepKey={null}
          filter={DEFAULT_APP_FILTER}
          onFilter={() => {}}
          current={null}
          onOpen={() => {}}
        />
      </QueryClientProvider>,
    )
    const names = [...container.querySelectorAll('button[aria-label^="Show the uninstall plan"]')]
    expect(names.map((b) => b.querySelector('span')?.textContent)).toEqual(['Big', 'Mid', 'Small'])
    const marks = container.querySelectorAll('button[aria-label^="At least this size"]')
    expect(marks).toHaveLength(1)
  })
})

it('keeps an uninstalled app in its place, disabled', () => {
  const [big, small] = [row('Big', 5000, null), row('Small', 10, null)]
  const client = new QueryClient()
  container = document.createElement('div')
  document.body.append(container)
  const root = createRoot(container)
  const show = (apps: AppRow[]) =>
    act(() =>
      root.render(
        <QueryClientProvider client={client}>
          <AppTable
            apps={apps}
            measured
            keepKey="0"
            filter={DEFAULT_APP_FILTER}
            onFilter={() => {}}
            current={null}
            onOpen={() => {}}
          />
        </QueryClientProvider>,
      ),
    )
  show([big, small])
  const place = placeOf('Small.app')
  show([small])

  expect(placeOf('Small.app')).toBe(place)
  expectGone(rowWith('Big.app'), 'No longer in this list')
  expectLive(rowWith('Small.app'))
})
