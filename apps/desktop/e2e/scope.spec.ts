import { readFileSync } from 'node:fs'
import { join } from 'node:path'

import { expect } from '@playwright/test'

import { test } from './fixture'

test('a root saved in the scope dialog stays in config.toml and scans in one click', async ({
  page,
  ws,
}) => {
  const web = join(ws.projects, 'web')
  const dialog = page.getByRole('dialog')
  const scope = page.getByRole('button', { name: /^Change the folder to scan/u })

  await scope.click()
  await dialog.getByLabel('Folder to scan').fill(web)
  await dialog.getByRole('button', { name: 'Save this folder' }).click()
  await expect(dialog.getByRole('button', { name: web, exact: true })).toBeVisible()
  expect(readFileSync(join(ws.root, 'config/dclean/config.toml'), 'utf8')).toContain(web)

  await page.reload()
  await scope.click()
  await expect(dialog.getByRole('button', { name: '~/projects', exact: true })).toBeVisible()
  await dialog.getByRole('button', { name: web, exact: true }).click()

  await expect(scope).toHaveAccessibleName(/projects\/web$/u)
  await expect(page.getByRole('heading', { name: 'You can get back' })).toBeVisible()
})
