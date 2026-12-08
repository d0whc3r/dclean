// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest'

import { Analysis } from './Analysis'
import { pick, render, stubApi } from './test/fixtures'

afterEach(() => vi.unstubAllGlobals())

it('links each finding to the view that acts on it and sends the result filter', async () => {
  const { calls } = stubApi()
  const errors = vi.spyOn(console, 'error')
  const { host, hrefs, unmount } = await render(Analysis)

  expect(host.textContent).toContain('700.0 MiB freed by 3 cleanups')
  expect(hrefs()).toEqual(
    expect.arrayContaining([
      '/cleanup?project=%2Fsrc%2Fold',
      '/cleanup?ecosystem=js',
      '/cleanup?rule=cargo&safety=safe',
      '/rules?q=flaky',
      '/history?q=flaky&failed=true',
    ]),
  )

  await pick(host, 'Result', 'Failed')

  expect(calls.findLast(([command]) => command === 'analysis')?.[1]).toContain('"ok":false')
  expect(errors).not.toHaveBeenCalled()
  unmount()
})
