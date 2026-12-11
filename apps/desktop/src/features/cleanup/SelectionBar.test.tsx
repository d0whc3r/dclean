// @vitest-environment happy-dom
import type { Candidate, SelectionSize } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { SelectionBar, type SelectionBarProps } from './SelectionBar'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function candidate(path: string, extra: Partial<Candidate> = {}): Candidate {
  return {
    path,
    size: 1024 ** 2,
    logical_bytes: 1024 ** 2,
    reclaimable_bytes: 1024 ** 2,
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
    guard: null,
    ...extra,
  }
}

/** Answers `measure_selection` with `size`, or never when it is undefined; records the bodies. */
function stubMeasure(size?: SelectionSize): string[] {
  const bodies: string[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>((url, init) => {
      if (url === '/api/measure_selection') {
        bodies.push(typeof init?.body === 'string' ? init.body : '')
        if (size === undefined) {
          return new Promise<Response>(() => {})
        }
        return Promise.resolve(new Response(JSON.stringify(size)))
      }
      return Promise.resolve(new Response('[]'))
    }),
  )
  return bodies
}

const NO_FREE = { volumes: [], left_out: [] }

function withQueries(node: ReactNode) {
  return <QueryClientProvider client={new QueryClient()}>{node}</QueryClientProvider>
}

afterEach(() => vi.unstubAllGlobals())

function mount(items: Candidate[]) {
  const noop = vi.fn<() => void>()
  const props: SelectionBarProps = {
    items,
    busy: false,
    onClear: noop,
    onDelete: noop,
    onTrash: noop,
    onRunCommands: noop,
    onPreferCommands: noop,
    onIgnore: noop,
    onProtect: vi.fn<(projects: string[]) => void>(),
  }
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  act(() => {
    root.render(withQueries(<SelectionBar {...props} />))
  })
  return { host, root }
}

describe('SelectionBar sizes', () => {
  it('shows the reclaimable bytes of the selection from measureSelection with the estimate reason', async () => {
    const bodies = stubMeasure({
      count: 2,
      size: 3 * 1024 ** 2,
      logical_bytes: 4 * 1024 ** 2,
      reclaimable_bytes: 2 * 1024 ** 2,
      estimated: true,
      size_notes: ['hard_links', 'clones'],
      free: NO_FREE,
    })
    const { host, root } = mount([candidate('/p/web/node_modules'), candidate('/p/api/target')])
    expect(host.textContent).toContain('measuring…')
    await act(async () => {
      await new Promise((resolve) => {
        setTimeout(resolve, 20)
      })
    })

    expect(bodies).toEqual([JSON.stringify({ paths: ['/p/api/target', '/p/web/node_modules'] })])
    expect(host.querySelector('[role="status"]')?.textContent).toBe(
      '2 selected, 3.0 MiB on disk, ~2.0 MiB reclaimable',
    )
    const estimate = host.querySelector('[aria-label="Estimate"]')
    expect(estimate?.textContent).toBe(
      'Estimate: The filesystem can share blocks between files (clones, reflinks), so a cleanup can free less.',
    )
    act(() => root.unmount())
    host.remove()
  })

  it('names snapshots in the estimate line and adds a cloud only line', async () => {
    stubMeasure({
      count: 1,
      size: 1024 ** 2,
      logical_bytes: 4 * 1024 ** 2,
      reclaimable_bytes: 1024 ** 2,
      estimated: true,
      size_notes: ['snapshots', 'cloud_only'],
      free: NO_FREE,
    })
    const { host, root } = mount([candidate('/p/web/node_modules')])
    await act(async () => {
      await new Promise((resolve) => {
        setTimeout(resolve, 20)
      })
    })
    expect(host.querySelector('[aria-label="Estimate"]')?.textContent).toBe(
      'Estimate: Local snapshots keep the blocks of deleted files until they expire, so free space can grow later.',
    )
    expect(host.querySelector('[aria-label="Cloud only"]')?.textContent).toBe(
      'Cloud only: Some files are in the cloud only, so they take no local space.',
    )
    act(() => root.unmount())
    host.remove()
  })

  it('shows no cloud only line without cloud-only files', async () => {
    stubMeasure({
      count: 1,
      size: 1024 ** 2,
      logical_bytes: 1024 ** 2,
      reclaimable_bytes: 1024 ** 2,
      estimated: false,
      size_notes: [],
      free: NO_FREE,
    })
    const { host, root } = mount([candidate('/p/web/node_modules')])
    await act(async () => {
      await new Promise((resolve) => {
        setTimeout(resolve, 20)
      })
    })
    expect(host.querySelector('[aria-label="Cloud only"]')).toBeNull()
    act(() => root.unmount())
    host.remove()
  })

  it('shows no estimate label for an exact measure', async () => {
    stubMeasure({
      count: 1,
      size: 1024 ** 2,
      logical_bytes: 1024 ** 2,
      reclaimable_bytes: 1024 ** 2,
      estimated: false,
      size_notes: [],
      free: NO_FREE,
    })
    const { host, root } = mount([candidate('/p/web/node_modules')])
    await act(async () => {
      await new Promise((resolve) => {
        setTimeout(resolve, 20)
      })
    })
    expect(host.textContent).toContain('1.0 MiB reclaimable')
    expect(host.querySelector('[aria-label="Estimate"]')).toBeNull()
    act(() => root.unmount())
    host.remove()
  })
})

describe('SelectionBar', () => {
  it('shows safety warning for caution/dangerous items and bulk actions for mixed commands', () => {
    const items = [
      candidate('/p/api/target', {
        rule_id: 'cargo',
        rule_name: 'Cargo',
        ecosystem: 'rust',
        clean_cmd: 'cargo clean',
        docs_url: null,
        safety: 'safe',
      }),
      candidate('/p/web/.next', {
        rule_id: 'nextjs',
        rule_name: 'Next.js',
        safety: 'caution',
      }),
    ]
    stubMeasure()
    const noop = vi.fn<() => void>()
    const onRunCommands = vi.fn<() => void>()
    const onPreferCommands = vi.fn<() => void>()
    const onIgnore = vi.fn<() => void>()
    const onProtect = vi.fn<(projects: string[]) => void>()

    const host = document.createElement('div')
    document.body.append(host)
    const root = createRoot(host)
    act(() => {
      root.render(
        withQueries(
          <SelectionBar
            items={items}
            busy={false}
            onClear={noop}
            onDelete={noop}
            onTrash={noop}
            onRunCommands={onRunCommands}
            onPreferCommands={onPreferCommands}
            onIgnore={onIgnore}
            onProtect={onProtect}
          />,
        ),
      )
    })

    expect(host.textContent).toContain('2 selected')
    expect(host.querySelector('[aria-label="Safety warning"]')).not.toBeNull()
    expect(host.textContent).toContain('1 Caution')
    expect(host.textContent).toContain('Run commands (1)')
    expect(host.textContent).toContain('Prefer commands')
    expect(host.textContent).toContain('Protect 2 projects')

    const buttons = [...host.querySelectorAll('button')]
    const click = (label: string) => {
      const btn = buttons.find((el) => el.textContent?.includes(label))
      expect(btn).toBeDefined()
      act(() => {
        btn?.click()
      })
    }

    click('Run commands (1)')
    expect(onRunCommands).toHaveBeenCalledOnce()

    click('Prefer commands')
    expect(onPreferCommands).toHaveBeenCalledOnce()

    click('Ignore')
    expect(onIgnore).toHaveBeenCalledOnce()

    click('Protect 2 projects')
    expect(onProtect).toHaveBeenCalledWith(['/p/api', '/p/web'])

    act(() => root.unmount())
    host.remove()
  })

  it('omits safety warning when only safe items are selected', () => {
    stubMeasure()
    const items = [candidate('/p/web/node_modules', { safety: 'safe' })]
    const noop = vi.fn<() => void>()
    const noopProtect = vi.fn<(projects: string[]) => void>()
    const host = document.createElement('div')
    document.body.append(host)
    const root = createRoot(host)
    act(() => {
      root.render(
        withQueries(
          <SelectionBar
            items={items}
            busy={false}
            onClear={noop}
            onDelete={noop}
            onTrash={noop}
            onRunCommands={noop}
            onPreferCommands={noop}
            onIgnore={noop}
            onProtect={noopProtect}
          />,
        ),
      )
    })

    expect(host.querySelector('[aria-label="Safety warning"]')).toBeNull()
    expect(host.textContent).toContain('Protect project')
    expect(host.textContent).not.toContain('Run clean commands')

    act(() => root.unmount())
    host.remove()
  })
})
