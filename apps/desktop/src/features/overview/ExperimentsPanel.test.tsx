// @vitest-environment happy-dom
import { act, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, expect, it } from 'vitest'

import { ExperimentsPanel } from './ExperimentsPanel'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const MIB = 1024 ** 2

function render(node: ReactNode) {
  const container = document.createElement('div')
  document.body.append(container)
  act(() => createRoot(container).render(node))
  return container
}

afterEach(() => {
  document.body.replaceChildren()
})

it('lists stale experiments with their count, size, and the age of the oldest, and no action', () => {
  const view = render(
    <ExperimentsPanel
      experiments={[
        { path: '/home/u/lab/experiments', size: 300 * MIB, days_unwritten: 45 },
        { path: '/home/u/app/tries', size: 100 * MIB, days_unwritten: 90 },
      ]}
    />,
  )
  const text = view.textContent ?? ''

  expect(text).toContain('2 scratch folders hold 400.0 MiB. The oldest has no write for 90 days.')
  expect(text).toContain('no clean action')
  expect(view.querySelectorAll('tbody tr')).toHaveLength(2)
  expect(view.querySelector('button, a')).toBeNull()
})

it('shows nothing when no folder is stale', () => {
  expect(render(<ExperimentsPanel experiments={[]} />).childElementCount).toBe(0)
})
