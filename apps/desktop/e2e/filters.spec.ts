import { expect, type Locator, type Page } from '@playwright/test'

import { scan, test } from './fixture'

/** The rows of the table `name`, without its header row. */
function rows(page: Page, name: string) {
  return page
    .getByRole('table', { name })
    .getByRole('row')
    .filter({ hasNot: page.getByRole('columnheader') })
}

async function box(locator: Locator) {
  const rect = await locator.boundingBox()
  if (rect === null) {
    throw new Error('the element is not in view')
  }
  return rect
}

/** Chooses `option` in the filter `label`, and checks that the filter and the bar keep their size. */
async function pickInPlace(page: Page, label: string, option: string) {
  const filter = page.getByRole('combobox', { name: label })
  const clear = page.getByRole('button', { name: 'Clear filters' }).first()
  const before = { filter: await box(filter), clear: await box(clear) }

  await filter.click()
  await page.getByRole('option', { name: option }).click()

  await expect(filter).toContainText(option)
  await expect(page.getByRole('button', { name: `Clear ${label}` })).toBeVisible()
  const after = { filter: await box(filter), clear: await box(clear) }
  expect(after.filter.width).toBe(before.filter.width)
  expect(after.clear.x).toBe(before.clear.x)
  expect(after.clear.y).toBe(before.clear.y)
}

test('a Cleanup filter keeps its size, and Clear filters brings back every row', async ({
  page,
}) => {
  await scan(page)
  await page.getByRole('link', { name: /^Cleanup /u }).click()
  const shown = rows(page, 'Cleanable folders')
  await expect(shown).toHaveCount(4)

  await pickInPlace(page, 'Ecosystem', 'Rust')
  await expect(shown).toHaveCount(1)
  await pickInPlace(page, 'Minimum size', '1 GiB or more')
  await expect(shown).toHaveCount(0)

  await page.getByRole('button', { name: 'Clear Minimum size' }).click()
  await expect(shown).toHaveCount(1)
  await page.getByRole('button', { name: 'Clear filters' }).first().click()
  await expect(shown).toHaveCount(4)
  await expect(page.getByRole('button', { name: 'Clear filters' }).first()).toBeDisabled()
})

test('a Rules filter keeps its size, and Clear filters brings back every rule', async ({
  page,
}) => {
  await scan(page)
  await page.getByRole('link', { name: /^Rules/u }).click()
  const shown = rows(page, 'Rules')
  await expect(shown.filter({ hasText: 'Flaky tool' })).toHaveCount(1)
  const all = await shown.count()

  await pickInPlace(page, 'Ecosystem', 'Go')
  await expect(shown).toHaveCount(1)
  await expect(shown).toContainText('Flaky tool')

  await page.getByRole('button', { name: 'Clear filters' }).first().click()
  await expect(shown).toHaveCount(all)
})
