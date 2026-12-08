// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'

import { Analysis } from './Analysis'
import { changeBars } from './chart-data'
import { DIFF, EMPTY_DATA, panel, pick, render, settle, stubApi } from './test/fixtures'

afterEach(() => vi.unstubAllGlobals())

const title = (host: HTMLElement, question: string) =>
  panel(host, question).querySelector('h2')?.textContent

const chartText = (host: HTMLElement, question: string) =>
  panel(host, question).querySelector('desc')?.textContent ??
  panel(host, question).querySelector('figcaption')?.textContent

it('gives each question one chart with a title that states the finding', async () => {
  stubApi()
  const { host, hrefs, unmount } = await render(Analysis)

  expect(title(host, 'Where is the space?')).toBe(
    'Rust · Cargo target holds 60% of the cleanable space',
  )
  expect(panel(host, 'Where is the space?').textContent).toContain(' Safe Caution Dangerous')
  expect(title(host, 'What changed')).toBe('Rust grew most: +100.0 MiB since Dec 1')
  expect(title(host, 'How much space')).toBe('700.0 MiB freed in this period, 57% by the Trash')
  expect(panel(host, 'How much space').textContent).toContain(' Deleted Clean command In the Trash')
  expect(title(host, 'What comes back')).toBe(
    'node regrows fastest, 150.0 MiB a day: clean it on a schedule',
  )
  expect(title(host, 'Which projects')).toBe(
    '1 project unchanged for 30 days or more holds 400.0 MiB',
  )
  expect(title(host, 'What failed?')).toBe('5 failed cleanups, most with "Permission denied"')
  expect(panel(host, 'What failed?').textContent).toContain('Give dclean access to the folder')
  expect(panel(host, 'Which projects').querySelector('ol a')?.getAttribute('href')).toBe(
    '/cleanup?project=%2Fsrc%2Fold',
  )
  expect(hrefs()).toContain('/history?q=cargo&failed=true')
  unmount()
})

it('draws growth and shrink as diverging bars', () => {
  const bars = changeBars(DIFF.by_ecosystem, true)

  expect(bars.map((b) => [b.name, b.value > 0, b.label])).toEqual([
    ['Rust', true, '+100.0 MiB'],
    ['JavaScript', false, '−50.0 MiB'],
  ])
})

it('hides the failures without failures, and says what to do in each empty chart', async () => {
  stubApi({ analysis: EMPTY_DATA, candidates: [], caches: [] })
  const { host, unmount } = await render(Analysis)
  const text = host.textContent

  expect(text).not.toContain('What failed?')
  expect(chartText(host, 'Where is the space?')).toBe('Run a scan to see where the space is.')
  expect(text).toContain('No cleanup in this period. Clean items in Cleanup, or widen the dates.')
  expect(text).toContain('Scan again some days after a clean to see what comes back.')
  expect(text).toContain('Every project of the last scans changed in the last 30 days.')
  expect(host.querySelectorAll('[role="img"]')).toHaveLength(1)
  unmount()
})

/** Types `value` in the date field `label`, as a person does. */
async function typeDay(host: HTMLElement, label: string, value: string) {
  const input = host.querySelector(`input[aria-label="${label}"]`)
  if (!(input instanceof HTMLInputElement)) {
    throw new TypeError(`no ${label} field`)
  }
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(input, value)
    input.dispatchEvent(new Event('input', { bubbles: true }))
  })
  await settle()
}

it('applies the period and scope filters to every chart at once', async () => {
  const { calls } = stubApi()
  const { host, unmount } = await render(Analysis)

  await pick(host, 'Ecosystem', 'Rust')
  await typeDay(host, 'From', '2026-11-28')

  const body = calls.findLast(([command]) => command === 'analysis')?.[1] ?? ''
  expect(body).toContain('"ecosystem":"rust"')
  expect(body).toContain(`"since":${Date.parse('2026-11-28T00:00:00Z') / 1000}`)
  expect(title(host, 'Where is the space?')).toBe(
    'Rust · Cargo target holds 100% of the cleanable space',
  )
  expect(chartText(host, 'What changed')).toBe('Rust +100.0 MiB')
  expect(host.querySelector('dd')?.textContent).toBe('600.0 MiB')
  unmount()
})

it('applies the project filter to the space, the changes, and the summary', async () => {
  stubApi()
  const { host, unmount } = await render(Analysis)

  await typeDay(host, 'Filter by project folder', 'WEB')

  expect(title(host, 'Where is the space?')).toBe(
    'JavaScript · node_modules holds 100% of the cleanable space',
  )
  expect(chartText(host, 'What changed')).toBe('/src/web −50.0 MiB')
  expect(host.querySelector('dd')?.textContent).toBe('300.0 MiB')
  unmount()
})
