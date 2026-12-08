import { expect } from '@playwright/test'

import { scan, test } from './fixture'

test('a first scan fills the Overview with the reclaimable space', async ({ page }) => {
  await expect(page.getByRole('heading', { name: 'No scan yet' })).toBeVisible()

  await scan(page)

  await expect(page.getByRole('link', { name: /^Cleanup 4/u })).toBeVisible()
  await expect(page.getByText('4 project folders')).toBeVisible()
})
