import { expect, type Page } from '@playwright/test'

import { test } from './fixture'

const SCROLL_BOX = '[role="table"][aria-label="Rules"] > [role="presentation"]'

/** The place of the scroll box of the Rules table in the window, and whether the page scrolls. */
async function layout(page: Page) {
  const box = page.locator(SCROLL_BOX)
  const rect = await box.boundingBox()
  const viewport = page.viewportSize()
  if (rect === null || viewport === null) {
    throw new Error('the Rules table has no scroll box in view')
  }
  // The e2e files build without the DOM types, so the page code is a string.
  const pageHeight = Number(await page.evaluate('document.documentElement.scrollHeight'))
  const overflow = Number(
    await page.evaluate(`(() => {
      const box = document.querySelector('${SCROLL_BOX}')
      return box.scrollHeight - box.clientHeight
    })()`),
  )
  return {
    pageScrolls: pageHeight > viewport.height,
    tableScrolls: overflow > 0,
    height: Math.round(rect.height),
    gapBelow: viewport.height - (rect.y + rect.height),
  }
}

test('a table grows to the bottom of the window, and keeps a minimum height', async ({ page }) => {
  // The Rules page needs more than 900 px above the minimum table, so the table has room to grow.
  await page.setViewportSize({ width: 1440, height: 1000 })
  await page.getByRole('link', { name: /^Rules/u }).click()
  await expect(page.getByRole('table', { name: 'Rules' })).toBeVisible()

  await expect.poll(async () => (await layout(page)).pageScrolls).toBe(false)
  const tall = await layout(page)
  expect(tall.tableScrolls).toBe(true)
  expect(tall.gapBelow).toBeLessThan(120)

  await page.setViewportSize({ width: 1440, height: 500 })
  await expect.poll(async () => (await layout(page)).height).toBe(288)
})
