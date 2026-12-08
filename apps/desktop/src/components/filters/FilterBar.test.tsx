// @vitest-environment happy-dom
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { FilterBar } from './FilterBar'
import { FilterSelect } from './FilterSelect'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const OPTIONS = [
  { value: '', label: 'All ecosystems' },
  { value: 'rust', label: 'Rust' },
]

describe('FilterBar', () => {
  let container: HTMLDivElement
  let root: Root
  const onQuery = vi.fn<(query: string) => void>()
  const onClearAll = vi.fn<() => void>()
  const onChange = vi.fn<(value: string) => void>()

  beforeEach(() => {
    container = document.createElement('div')
    document.body.append(container)
    root = createRoot(container)
  })

  afterEach(() => {
    act(() => root.unmount())
    container.remove()
    vi.resetAllMocks()
  })

  function render(query: string, ecosystem: string) {
    act(() =>
      root.render(
        <FilterBar
          label="Filter by path"
          query={query}
          onQuery={onQuery}
          active={ecosystem !== ''}
          onClearAll={onClearAll}
          shown={ecosystem === '' ? 3 : 1}
        >
          <FilterSelect
            label="Ecosystem"
            value={ecosystem}
            clearValue=""
            options={OPTIONS}
            onChange={onChange}
          />
        </FilterBar>,
      ),
    )
  }

  const get = (selector: string) => {
    const element = container.querySelector(selector)
    if (!(element instanceof HTMLElement)) {
      throw new TypeError(`no ${selector}`)
    }
    return element
  }
  const trigger = () => get('[role="combobox"]')
  const clearOne = () => get('button[aria-label="Clear Ecosystem"]')
  const clearAll = () => {
    const button = [...container.querySelectorAll('button')].find(
      (b) => b.textContent === 'Clear filters',
    )
    if (button === undefined) {
      throw new TypeError('no Clear filters')
    }
    return button
  }

  it('labels the search and each filter for screen readers', () => {
    render('', '')
    expect(get('input[type="search"]').getAttribute('aria-label')).toBe('Filter by path')
    expect(trigger().getAttribute('aria-label')).toBe('Ecosystem')
  })

  it('keeps the width of a filter when a value is chosen, and lays its clear button over it', () => {
    render('', '')
    expect(trigger().className).toContain('w-40')
    expect(container.querySelector('button[aria-label="Clear Ecosystem"]')).toBeNull()

    render('', 'rust')
    expect(trigger().className).toContain('w-40')
    expect(clearOne().className).toContain('absolute')
  })

  it('marks only an active filter, and its clear button puts back the value that keeps every row', () => {
    render('', '')
    expect(container.querySelector('[data-active]')).toBeNull()

    render('', 'rust')
    expect(clearOne().closest('[data-active]')).not.toBeNull()
    act(() => clearOne().click())
    expect(onChange).toHaveBeenCalledWith('')
    expect(document.activeElement).toBe(trigger())
  })

  it('tells screen readers how many rows the filters show', () => {
    render('', '')
    expect(get('[role="status"]').textContent).toBe('3 shown')

    render('', 'rust')
    expect(get('[role="status"]').textContent).toBe('1 shown')
    expect(get('[role="group"][aria-label="Filters"]')).toBe(container.firstElementChild)
  })

  it('turns Clear filters on only when a filter or the search is set, and it clears both', () => {
    render('', '')
    expect(clearAll().disabled).toBe(true)

    render('web', '')
    expect(clearAll().disabled).toBe(false)

    render('web', 'rust')
    act(() => clearAll().click())
    expect(onQuery).toHaveBeenCalledWith('')
    expect(onClearAll).toHaveBeenCalledTimes(1)
    expect(document.activeElement).toBe(get('input[type="search"]'))
  })
})
