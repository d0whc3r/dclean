// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest'

import { AnalysisSummary } from './AnalysisSummary'
import { ruleSpace } from './chart-data'
import { EMPTY_FORM } from './filters'
import {
  CACHES,
  CANDIDATES,
  click,
  DATA,
  DIFF,
  EMPTY_DATA,
  NO_DIFF,
  render,
  settle,
  stubApi,
} from './test/fixtures'

afterEach(() => vi.unstubAllGlobals())

const RULES = ruleSpace(CANDIDATES, CACHES)

const stats = (host: HTMLElement) =>
  [...host.querySelectorAll('dt')].map((dt) => [dt.textContent, dt.nextElementSibling?.textContent])

it('answers the main questions in plain words and large numbers', async () => {
  stubApi()
  const { host, hrefs, unmount } = await render(() => (
    <AnalysisSummary data={DATA} diff={DIFF} rules={RULES} form={EMPTY_FORM} />
  ))

  expect(stats(host)).toEqual([
    ['Can be freed now', '1000.0 MiB'],
    ['Freed in this period', '700.0 MiB'],
    ['Grew since the last scan', '+50.0 MiB'],
  ])
  const text = host.textContent
  // The build artifacts are the cleanable total of the scan, the one the scan comparison counts.
  expect(text).toContain(
    '900.0 MiB of build artifacts and 100.0 MiB in tool caches, in this scope.',
  )
  expect(text).toContain('400.0 MiB of it is in the Trash until you empty it.')
  expect(text).toContain(
    '+50.0 MiB of build artifacts since the scan of 2026-12-01: Rust grew most, +100.0 MiB.',
  )
  // The first recommendation of dclean-app is the best action.
  expect(text).toContain('Clean the stale project /src/old: 400.0 MiB, unchanged for 90 days.')
  const button = [...host.querySelectorAll('a')].find(
    (a) => a.textContent === 'Review the stale project',
  )
  expect(button?.getAttribute('href')).toBe('/cleanup?project=%2Fsrc%2Fold')
  expect(hrefs()).toHaveLength(1)
  unmount()
})

it('acts on the first recommendation, else on the build artifacts, in the scope', async () => {
  stubApi()
  const failing = { ...DATA, recommendations: DATA.recommendations.slice(2) }
  const first = await render(() => (
    <AnalysisSummary
      data={failing}
      diff={DIFF}
      rules={RULES}
      form={{ ...EMPTY_FORM, ecosystem: 'js' }}
    />
  ))
  expect(first.host.textContent).toContain('Check the rule cargo: 3 cleanups failed.')
  expect(first.hrefs()).toEqual(['/history?q=cargo&failed=true'])
  // The growth follows the ecosystem filter.
  expect(stats(first.host)[2]).toEqual(['Grew since the last scan', '−50.0 MiB'])
  first.unmount()

  const none = await render(() => (
    <AnalysisSummary
      data={{ ...DATA, recommendations: [] }}
      diff={DIFF}
      rules={RULES}
      form={EMPTY_FORM}
    />
  ))
  expect(none.host.textContent).toContain(
    'The last scan found 900.0 MiB of build artifacts in this scope.',
  )
  expect(none.hrefs()).toEqual(['/cleanup'])
  none.unmount()
})

it('says what to do when there is nothing to show, and its button starts a scan', async () => {
  const { calls } = stubApi()
  const { host, unmount } = await render(() => (
    <AnalysisSummary data={EMPTY_DATA} diff={NO_DIFF} rules={[]} form={EMPTY_FORM} />
  ))
  const text = host.textContent

  expect(text).toContain('Run a scan to see where the space is.')
  expect(text).toContain('No cleanup in this period. Clean items in Cleanup.')
  expect(text).toContain('No scan of this folder yet.')
  expect(text).toContain('Nothing to clean now. Run a scan to find new artifacts.')
  click([...host.querySelectorAll('button')].find((b) => b.textContent === 'Scan again'))
  await settle()
  expect(calls.map(([command]) => command)).toContain('start_scan')
  unmount()
})
