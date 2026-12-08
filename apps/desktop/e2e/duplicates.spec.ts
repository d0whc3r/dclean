import { expect } from '@playwright/test'

import { test } from './fixture'

test('a search shows the duplicate groups, and grouping by category shows the categories', async ({
  page,
  ws,
}) => {
  await page.getByRole('link', { name: /^Duplicates/u }).click()
  await page.getByRole('textbox', { name: 'Folder' }).fill(ws.dupes)
  await page.getByLabel('Smallest file, MiB').fill('0')
  await page.getByRole('button', { name: 'Find duplicates' }).click()

  const groups = page.getByRole('region', { name: 'Duplicate groups' })
  await expect(groups.getByRole('checkbox', { name: /^Select \//u })).toHaveCount(4)
  await expect(groups.getByRole('heading')).toHaveCount(0)

  await groups.getByRole('combobox', { name: 'Group by' }).click()
  await page.getByRole('option', { name: 'Category' }).click()

  await expect(groups.getByRole('heading', { name: /Documents, 1 group$/u })).toBeVisible()
  await expect(groups.getByRole('heading', { name: /Media, 1 group$/u })).toBeVisible()
  await expect(groups.getByRole('checkbox', { name: /^Select \//u })).toHaveCount(4)
  await expect(groups.getByRole('button', { name: 'Move to Trash' })).toBeVisible()
})
