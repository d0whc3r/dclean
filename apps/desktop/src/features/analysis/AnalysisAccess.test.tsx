// @vitest-environment happy-dom
import { act } from 'react'
import { afterEach, expect, it, vi } from 'vitest'

import { Analysis } from './Analysis'
import { click, panel, render, settle, stubApi } from './test/fixtures'

afterEach(() => vi.unstubAllGlobals())

const CHARTS = ['Where is the space?', 'What changed', 'How much space', 'What comes back']
const LISTS = ['Which projects', 'What failed?']

it('gives each chart a text alternative, a keyboard path, and a Show data table', async () => {
  stubApi()
  const { host, unmount } = await render(Analysis)

  expect(host.querySelectorAll('svg[role="img"]')).toHaveLength(CHARTS.length)
  for (const question of CHARTS) {
    const card = panel(host, question)
    const charts = card.querySelectorAll('svg[role="img"]')
    expect(charts).toHaveLength(1)
    // The chart takes focus, names its finding, and lists its values in words.
    expect(charts[0]?.getAttribute('tabindex')).toBe('0')
    expect(charts[0]?.getAttribute('aria-label')).toBe(card.querySelector('h2')?.textContent)
    expect(charts[0]?.querySelector('desc')?.textContent).not.toBe('')
    expect(card.querySelector('figcaption')?.textContent).not.toBe('')
  }
  for (const question of [...CHARTS, ...LISTS]) {
    const card = panel(host, question)
    const details = card.querySelector('details')
    expect(details?.querySelector('summary')?.textContent).toBe('Show data')
    expect(details?.querySelector('table caption')?.textContent).not.toBe('')
  }
  const cell = (question: string) =>
    [...panel(host, question).querySelectorAll('details td')].map((td) => td.textContent)
  expect(cell('Where is the space?')).toEqual(
    expect.arrayContaining(['600.0 MiB', '300.0 MiB', '100.0 MiB']),
  )
  expect(cell('How much space')).toEqual(
    expect.arrayContaining(['2026-11-27', '200.0 MiB', '400.0 MiB', '100.0 MiB']),
  )
  expect(cell('What changed')).toEqual(expect.arrayContaining(['+100.0 MiB (+20%), grew']))
  expect(cell('Which projects')).toEqual(expect.arrayContaining(['400.0 MiB', '90']))
  // A tool cache links to Tool caches, a build artifact to Cleanup.
  const links = [...panel(host, 'Where is the space?').querySelectorAll('details a')].map((a) =>
    a.getAttribute('href'),
  )
  expect(links).toEqual([
    '/cleanup?rule=cargo&safety=safe',
    '/cleanup?rule=node&safety=caution',
    '/caches?rule=npm-cache',
  ])
  unmount()
})

it('shows the tooltip of a bar when the chart has the keyboard focus', async () => {
  stubApi()
  const { host, unmount } = await render(Analysis)
  const chart = panel(host, 'Where is the space?').querySelector('svg[role="img"]')
  if (!(chart instanceof SVGElement)) {
    throw new TypeError('no chart')
  }

  act(() => chart.focus())
  act(() => {
    chart.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }))
  })
  await settle()

  expect(document.activeElement).toBe(chart)
  expect(document.body.textContent).toMatch(/· [\w ]+Cleanable\d+\.\d MiB \(\d+%\)Safety\w+Items1/u)
  unmount()
})

it('describes the period and the split by method, daily or as a running total', async () => {
  stubApi()
  const { host, unmount } = await render(Analysis)
  const card = panel(host, 'How much space')
  const desc = () => card.querySelector('svg[role="img"] desc')?.textContent

  expect(desc()).toBe(
    'Space freed each day from 2026-11-27 to 2026-11-29, 700.0 MiB in all: 200.0 MiB deleted, 100.0 MiB by clean commands, and 400.0 MiB moved to the Trash.',
  )
  click([...card.querySelectorAll('button')].find((b) => b.textContent === 'Running total'))
  await settle()
  expect(desc()).toMatch(
    /^Running total of the space freed from 2026-11-27 to 2026-11-29\. It reaches 700\.0 MiB/u,
  )
  unmount()
})

/** The fills of the marks of every chart. */
function fills(host: HTMLElement): string[] {
  return [...host.querySelectorAll('svg[role="img"] rect[fill]')].map(
    (rect) => rect.getAttribute('fill') ?? '',
  )
}

it('colors the marks with the ecosystem, safety, and method tokens of the design system', async () => {
  stubApi()
  const { host, unmount } = await render(Analysis)

  // A token resolves for the theme in CSS, so the marks never hold a raw color.
  expect(new Set(fills(host))).toEqual(
    new Set([
      'var(--color-success)',
      'var(--color-primary)',
      'var(--color-destructive)',
      'var(--color-eco-rust)',
      'var(--color-eco-js)',
      'var(--color-mark-trash)',
    ]),
  )
  unmount()
})
