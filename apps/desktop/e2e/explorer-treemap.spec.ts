import { expect } from '@playwright/test'

import { scan, test } from './fixture'

test('the Explorer treemap shows two levels, and the keyboard moves through it', async ({
  page,
}) => {
  await scan(page)
  await page.getByRole('link', { name: /^Explorer/u }).click()
  const treemap = page.getByRole('group', { name: /^Treemap of the folders in /u })
  const tile = (name: string) =>
    treemap.getByRole('button', { name: new RegExp(`^${name}, `, 'u') })
  const here = page.getByRole('navigation', { name: 'Path' }).locator('[aria-current="page"]')

  // The default depth of 2 draws the artifact folder inside its project.
  await expect(tile('target')).toBeVisible()
  await page.getByRole('group', { name: 'Treemap depth' }).getByText('1 level').click()
  await expect(tile('target')).toHaveCount(0)
  await page.getByRole('group', { name: 'Treemap depth' }).getByText('2 levels').click()
  await expect(tile('target')).toBeVisible()

  await tile('api').focus()
  await page.keyboard.press('ArrowRight')
  await expect(tile('api')).not.toBeFocused()
  await page.keyboard.press('ArrowLeft')
  await expect(tile('api')).toBeFocused()

  await page.keyboard.press('Enter')
  await expect(here).toHaveText('api')
  await expect(tile('target')).toBeFocused()

  await page.keyboard.press('Backspace')
  await expect(here).not.toHaveText('api')
  await expect(tile('api')).toBeFocused()

  // As in Finder, Backspace was a new visit: Back returns to api.
  await page.getByRole('button', { name: 'Back', exact: true }).click()
  await expect(here).toHaveText('api')
  await page.keyboard.press('Alt+ArrowLeft')
  await expect(here).not.toHaveText('api')
  await expect(page.getByRole('button', { name: 'Back', exact: true })).toBeDisabled()
  await page.keyboard.press('Alt+ArrowRight')
  await expect(here).toHaveText('api')
  await expect(page.getByRole('button', { name: 'Forward', exact: true })).toBeEnabled()
})
