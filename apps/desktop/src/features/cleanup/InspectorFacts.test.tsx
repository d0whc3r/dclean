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
  logical_bytes: 2 * 1024 ** 2,
  reclaimable_bytes: 512 * 1024,
  estimated: true,
  size_notes: ['hard_links', 'clones'],
  rule_id: 'cargo',
  rule_name: 'Cargo',
  ecosystem: 'rust',
  safety: 'safe',
  marker: 'Cargo.toml',
  clean_cmd: 'cargo clean',
  docs_url: 'https://doc.rust-lang.org/cargo/commands/cargo-clean.html',
  items: [],
  restore: 'cargo build',
  report_only: false,
  project: '/p/app',
  group: { key: '/p/app', name: '', source: 'marker', checkout: null, reason: null },
  guard: null,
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

it('shows the disk, logical, and reclaimable bytes with one explanation per note', () => {
  const { host, root } = render(CARGO)
  const facts = Object.fromEntries(
    [...host.querySelectorAll('dt')].map((dt) => [dt.textContent, dt.nextElementSibling]),
  )
  expect(facts.Disk?.textContent).toBe('1.0 MiB')
  expect(facts.Logical?.textContent).toBe('2.0 MiB')
  expect(facts.Reclaimable?.textContent).toBe('~512.0 KiB (estimate)')
  const notes = [...(facts['Why the sizes differ']?.querySelectorAll('li') ?? [])]
  expect(notes.map((li) => li.textContent)).toEqual([
    'Some files have hard links outside, so their blocks stay after the cleanup.',
    'The filesystem can share blocks between files (clones, reflinks), so a cleanup can free less.',
  ])
  act(() => root.unmount())
})

it('shows no estimate and no notes for an exact measure', () => {
  const exact = { ...CARGO, estimated: false, size_notes: [], reclaimable_bytes: 1024 ** 2 }
  const { host, root } = render(exact)
  expect(host.textContent).not.toContain('estimate')
  expect(host.textContent).not.toContain('Why the sizes differ')
  act(() => root.unmount())
})

it('shows a cloud only state for a cloud-only candidate with no local space', () => {
  const cloud: Candidate = {
    ...CARGO,
    size: 0,
    reclaimable_bytes: 0,
    estimated: false,
    size_notes: ['cloud_only'],
  }
  const { host, root } = render(cloud)
  const facts = Object.fromEntries(
    [...host.querySelectorAll('dt')].map((dt) => [dt.textContent, dt.nextElementSibling]),
  )
  expect(facts.Disk?.textContent).toBe('Cloud only: takes no local space')
  expect(facts.Logical?.textContent).toBe('2.0 MiB')
  const notes = [...(facts['Why the sizes differ']?.querySelectorAll('li') ?? [])]
  expect(notes.map((li) => li.textContent)).toEqual([
    'Some files are in the cloud only, so they take no local space.',
  ])
  act(() => root.unmount())
})

it('shows the disk bytes, not the cloud only state, for a local candidate', () => {
  const { host, root } = render({ ...CARGO, size_notes: ['snapshots'] })
  const disk = [...host.querySelectorAll('dt')].find((dt) => dt.textContent === 'Disk')
  expect(disk?.nextElementSibling?.textContent).toBe('1.0 MiB')
  expect(host.textContent).not.toContain('Cloud only')
  act(() => root.unmount())
})

it('offers no documentation for a rule without docs_url', () => {
  const { root, docs } = render({ ...CARGO, docs_url: null })
  expect(docs).toBeUndefined()
  act(() => root.unmount())
})
