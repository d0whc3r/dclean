// @vitest-environment happy-dom
import type { Candidate } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { expect, it } from 'vitest'

import { bulkSelectable } from '@/features/cleanup/grouping'
import { sumCleanable } from '@/lib/format'

import { CacheAction } from './CacheAction'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function candidate(patch: Partial<Candidate> = {}): Candidate {
  return {
    path: '/home/u/VirtualBox VMs',
    size: 40 * 1024 ** 3,
    logical_bytes: 40 * 1024 ** 3,
    reclaimable_bytes: 40 * 1024 ** 3,
    estimated: false,
    size_notes: [],
    rule_id: 'virtualbox-vms',
    rule_name: 'VirtualBox VMs',
    ecosystem: 'containers',
    safety: 'dangerous',
    marker: null,
    clean_cmd: null,
    docs_url: null,
    restore: '',
    items: [],
    report_only: true,
    project: null,
    group: { key: '/', name: '', source: 'folder', checkout: null, reason: null },
    guard: null,
    ...patch,
  }
}

it('offers no cleanup of a report-only match and keeps it out of the cleanable bytes', () => {
  const vm = candidate()
  const cache = candidate({ path: '/home/u/.cache/pip', size: 1024, report_only: false })
  expect(bulkSelectable(vm)).toBe(false)
  expect(bulkSelectable(cache)).toBe(true)
  expect(sumCleanable([vm, cache])).toBe(1024)

  const host = document.createElement('div')
  document.body.append(host)
  act(() => {
    createRoot(host).render(
      <QueryClientProvider client={new QueryClient()}>
        <CacheAction
          cache={vm}
          busy={false}
          onTrash={() => {}}
          onRun={() => {}}
          onExplore={() => {}}
          onRemoveItems={() => {}}
        />
      </QueryClientProvider>,
    )
  })
  // Only the menu of basic actions: no Run and no Trash.
  const buttons = [...host.querySelectorAll('button')].map((b) => b.getAttribute('aria-label'))
  expect(buttons).toEqual(['More actions for VirtualBox VMs'])
})
