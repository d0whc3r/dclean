// @vitest-environment happy-dom
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { Boundary } from './Failure'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let broken = true

function Fragile() {
  if (broken) {
    throw new Error('the treemap broke')
  }
  return <p>The treemap</p>
}

describe('Boundary', () => {
  let container: HTMLDivElement
  let root: Root

  beforeEach(() => {
    broken = true
    vi.spyOn(console, 'error').mockImplementation(() => {})
    container = document.createElement('div')
    document.body.append(container)
    root = createRoot(container)
  })

  afterEach(() => {
    act(() => root.unmount())
    container.remove()
    vi.restoreAllMocks()
  })

  it('shows the failure in place of the child, and Try again renders the child again', () => {
    act(() =>
      root.render(
        <main>
          <p>The rest of the view</p>
          <Boundary>
            <Fragile />
          </Boundary>
        </main>,
      ),
    )

    expect(container.textContent).toContain('The rest of the view')
    expect(container.querySelector('[role="alert"] h2')?.textContent).toBe('This panel failed')
    expect(container.textContent).toContain('the treemap broke')
    expect(console.error).toHaveBeenCalledWith('dclean: This panel failed at /', expect.any(Error))

    broken = false
    const retry = [...container.querySelectorAll('button')].find(
      (button) => button.textContent === 'Try again',
    )
    act(() => retry?.click())

    expect(container.textContent).toContain('The treemap')
    expect(container.querySelector('[role="alert"]')).toBeNull()
  })
})
