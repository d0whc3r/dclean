import type { Candidate, ItemList } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, vi } from 'vitest'

import { CacheAction } from './CacheAction'
import { RemoveItemDialog } from './RemoveItemDialog'

/** The CacheAction tests: a cache row, its action column rendered alone, and the dialog helpers. */

export function cache(patch: Partial<Candidate> = {}): Candidate {
  return {
    path: '/home/u/.cache/pip',
    size: 1024,
    logical_bytes: 1024,
    reclaimable_bytes: 1024,
    estimated: false,
    size_notes: [],
    rule_id: 'pip',
    rule_name: 'pip cache',
    ecosystem: 'python',
    safety: 'safe',
    marker: null,
    clean_cmd: null,
    docs_url: null,
    manual_cmd: null,
    items: [],
    restore: '',
    report_only: false,
    project: null,
    group: { key: '/', name: '', source: 'folder', checkout: null, reason: null },
    guard: null,
    ...patch,
  }
}

export function render(row: Candidate, onExplore: (path: string) => void = () => {}) {
  const host = document.createElement('div')
  document.body.append(host)
  const root = createRoot(host)
  const client = new QueryClient()
  // The table owns the "Remove one…" dialog of a row: the harness draws it the same way.
  const draw = (removing: Candidate | null) => {
    root.render(
      <QueryClientProvider client={client}>
        <CacheAction
          cache={row}
          busy={false}
          onTrash={() => {}}
          onRun={() => {}}
          onExplore={onExplore}
          onRemoveItems={draw}
        />
        {removing !== null && <RemoveItemDialog cache={removing} open onClose={() => draw(null)} />}
      </QueryClientProvider>,
    )
  }
  act(() => draw(null))
  return host
}

/** Opens the menu of a row and gives the labels of its items. */
export async function menuItems(host: HTMLElement, name: string): Promise<string[]> {
  const trigger = host.querySelector<HTMLButtonElement>(`[aria-label="More actions for ${name}"]`)
  expect(trigger).not.toBeNull()
  await act(async () => {
    trigger?.click()
    await Promise.resolve()
  })
  return [...document.querySelectorAll('[role="menuitem"]')].map((i) => i.textContent ?? '')
}

export const BOXES = cache({
  path: '/home/u/.vagrant.d/boxes',
  rule_name: 'Vagrant boxes',
  report_only: true,
  items: [
    {
      name: 'box',
      format: 'table',
      remove: 'vagrant box remove <name> --provider <provider> --box-version <version>',
    },
  ],
})

export const MODELS = cache({
  path: '/home/u/.ollama/models',
  rule_name: 'Ollama models',
  report_only: true,
  items: [{ name: 'model', format: 'subfolders' }],
})

export const BOX_LIST: ItemList = {
  name: 'box',
  format: 'table',
  fields: ['provider', 'version', 'name'],
  remove: 'vagrant box remove <name> --provider <provider> --box-version <version>',
  rows: [
    { values: ['virtualbox', '1.2.0', 'ubuntu/jammy64'], label: null, size: null },
    { values: ['libvirt', '4.3.12', 'generic/debian12'], label: null, size: null },
  ],
  error: null,
}

/** Clicks an element and lets the queries and the dialog settle. */
export async function click(element: HTMLElement | null | undefined): Promise<void> {
  await act(async () => {
    element?.click()
    await new Promise((resolve) => {
      setTimeout(resolve, 0)
    })
  })
}

export function button(name: string): HTMLButtonElement | undefined {
  return [...document.querySelectorAll<HTMLButtonElement>('button')].find(
    (b) => b.textContent === name,
  )
}

/** Opens the "Remove one…" dialog and waits until the list call settles. */
export async function openRemoveOne(): Promise<void> {
  await click(button('Remove one…'))
  await vi.waitFor(() => {
    expect(document.body.textContent).not.toContain('Listing the items…')
  })
}

export function checkbox(name: string): HTMLElement | null {
  return document.querySelector<HTMLElement>(`[role="checkbox"][aria-label="${name}"]`)
}
