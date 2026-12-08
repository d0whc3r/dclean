// @vitest-environment happy-dom
import type { Candidate } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, it, vi } from 'vitest'

import { InspectorFacts } from './InspectorFacts'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const CARGO: Candidate = {
  path: '/p/app/target',
  size: 1024 ** 2,
  rule_id: 'cargo',
  rule_name: 'Cargo',
  ecosystem: 'rust',
  safety: 'safe',
  marker: 'Cargo.toml',
  clean_cmd: 'cargo clean',
  docs_url: 'https://doc.rust-lang.org/cargo/commands/cargo-clean.html',
  restore: 'cargo build',
  project: '/p/app',
}

afterEach(() => vi.unstubAllGlobals())

function render(candidate: Candidate) {
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  act(() => {
    root.render(
      <QueryClientProvider client={new QueryClient()}>
        <InspectorFacts candidate={candidate} />
      </QueryClientProvider>,
    )
  })
  const docs = [...host.querySelectorAll('button')].find(
    (b) => b.textContent === 'Documentation of the command',
  )
  return { host, root, docs }
}

it('opens the documentation of the clean command and shows a refusal', async () => {
  const bodies: string[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn<typeof fetch>((url, init) => {
      if (url === '/api/open_rule_docs') {
        bodies.push(typeof init?.body === 'string' ? init.body : '')
        const message = 'cannot start xdg-open'
        return Promise.resolve(new Response(JSON.stringify({ message }), { status: 500 }))
      }
      return Promise.resolve(new Response('[]'))
    }),
  )
  const { host, root, docs } = render(CARGO)
  await act(async () => {
    docs?.click()
    await new Promise((resolve) => {
      setTimeout(resolve, 20)
    })
  })

  expect(bodies).toEqual([JSON.stringify({ id: 'cargo' })])
  expect(host.querySelector('[role="alert"]')?.textContent).toBe('cannot start xdg-open')
  act(() => root.unmount())
})

it('offers no documentation for a rule without docs_url', () => {
  const { root, docs } = render({ ...CARGO, docs_url: null })
  expect(docs).toBeUndefined()
  act(() => root.unmount())
})
