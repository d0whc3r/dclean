// @vitest-environment happy-dom
import type { Candidate } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { SelectionBar } from './SelectionBar'

const toast = vi.hoisted(() => vi.fn())
vi.mock('sonner', () => ({ toast }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

afterEach(() => vi.unstubAllGlobals())

const ITEM: Candidate = {
  path: '/p/my app/node_modules',
  size: 1024,
  logical_bytes: 1024,
  reclaimable_bytes: 1024,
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
  project: '/p/my app',
  group: { key: '/p/my app', name: '', source: 'marker', checkout: null, reason: null },
  guard: null,
}

function mount(items: Candidate[]) {
  const noop = vi.fn<() => void>()
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  act(() => {
    root.render(
      <QueryClientProvider client={new QueryClient()}>
        <SelectionBar
          items={items}
          busy={false}
          onClear={noop}
          onDelete={noop}
          onTrash={noop}
          onRunCommands={noop}
          onPreferCommands={noop}
          onIgnore={noop}
          onProtect={noop}
        />
      </QueryClientProvider>,
    )
  })
  return { host, root }
}

describe('SelectionBar copy', () => {
  it('copies the selection as a prompt and as a list of paths', async () => {
    const bodies: string[] = []
    vi.stubGlobal(
      'fetch',
      vi.fn<typeof fetch>((url, init) => {
        if (url === '/api/export_selection') {
          bodies.push(typeof init?.body === 'string' ? init.body : '')
          const exported = { prompt: 'PROMPT', paths: '/p/my app/node_modules\n', left_out: 1 }
          return Promise.resolve(new Response(JSON.stringify(exported)))
        }
        return new Promise<Response>(() => {})
      }),
    )
    const writeText = vi.fn(() => Promise.resolve())
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    const { host, root } = mount([ITEM])
    const button = (label: string) =>
      [...host.querySelectorAll('button')].find((el) => el.textContent === label)

    act(() => button('Copy prompt')?.click())
    await vi.waitFor(() => {
      expect(writeText).toHaveBeenLastCalledWith('PROMPT')
    })
    await vi.waitFor(() => {
      expect(toast).toHaveBeenLastCalledWith(
        '1 left out of the copy: the name is not valid UTF-8 or holds a control character.',
      )
    })
    expect(toast).toHaveBeenCalledWith('Copied the prompt for an agent.')
    act(() => button('Copy paths')?.click())
    await vi.waitFor(() => {
      expect(writeText).toHaveBeenLastCalledWith('/p/my app/node_modules\n')
    })
    expect(bodies).toEqual([
      JSON.stringify({ paths: ['/p/my app/node_modules'] }),
      JSON.stringify({ paths: ['/p/my app/node_modules'] }),
    ])
    act(() => root.unmount())
    host.remove()
  })
})
