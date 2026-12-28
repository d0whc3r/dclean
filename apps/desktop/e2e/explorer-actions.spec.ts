import { existsSync } from 'node:fs'
import { join } from 'node:path'

import { expect } from '@playwright/test'

import { scan, test } from './fixture'

test('the menu of a folder with findings moves it to the Trash, and its row stays, disabled', async ({
  page,
  ws,
}) => {
  // ponytail: on macOS the trash crate uses the Trash of the real user, not the temporary HOME;
  // the moved folder is a 256 KiB fixture. CI runs the suite on Linux, inside the HOME.
  await scan(page)
  await page.getByRole('link', { name: /^Explorer/u }).click()
  const grid = page.getByRole('table', { name: 'Folders and files, largest first' })
  await grid.getByRole('row').filter({ hasText: 'web' }).click()
  const folder = grid.getByRole('row').filter({ hasText: 'node_modules' })

  await folder.click({ button: 'right' })
  const menu = page.getByRole('menu', { name: 'Actions for node_modules' })
  await menu.getByRole('menuitem', { name: 'Move to Trash' }).click()

  await expect(folder).toHaveAttribute('aria-disabled', 'true')
  await expect(folder).toContainText('In the Trash')
  await expect(grid.getByRole('row').filter({ hasText: 'package.json' })).toBeVisible()
  expect(existsSync(join(ws.projects, 'web/node_modules'))).toBe(false)
})
