import { expect } from '@playwright/test'

import { test } from './fixture'

test('a search shows the duplicate groups, and grouping by category shows the categories', async ({
  page,
  ws,
}) => {
  await page.getByRole('link', { name: /^Duplicates/u }).click()
  await page.getByRole('textbox', { name: 'Folder', exact: true }).fill(ws.dupes)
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

test('a reference folder labels its copies, and the reference selection picks only the others', async ({
  page,
  ws,
}) => {
  await page.getByRole('link', { name: /^Duplicates/u }).click()
  await page.getByRole('textbox', { name: 'Folder', exact: true }).fill(ws.dupes)
  await page.getByRole('textbox', { name: 'Reference folders' }).fill(`${ws.dupes}/photos`)
  await page.getByRole('button', { name: 'Add reference' }).click()
  await page.getByLabel('Smallest file, MiB').fill('0')
  await page.getByRole('button', { name: 'Find duplicates' }).click()

  const groups = page.getByRole('region', { name: 'Duplicate groups' })
  const reference = groups.getByRole('checkbox', { name: /photos\/a\.jpg$/u })
  await expect(reference).toBeDisabled()
  await expect(groups.getByText('Reference', { exact: true })).toHaveCount(1)

  await groups.getByRole('button', { name: 'Select copies with a reference' }).click()
  await expect(groups.getByRole('checkbox', { name: /backup\/a\.jpg$/u })).toBeChecked()
  await expect(groups.getByRole('checkbox', { checked: true })).toHaveCount(1)

  await groups.getByRole('button', { name: 'Move to Trash' }).click()
  await expect(page.getByRole('alertdialog')).toContainText('Move the selected copies')
  await page.getByRole('button', { name: 'Cancel' }).click()
})
