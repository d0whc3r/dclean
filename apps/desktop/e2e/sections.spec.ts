import { existsSync, mkdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

import { expect, test as base } from '@playwright/test'

import { makeWorkspace, scan, startServer, test } from './fixture'

/** The text of `path`, or '' until the server writes it. */
function read(path: string) {
  return existsSync(path) ? readFileSync(path, 'utf8') : ''
}

test('an Overview ecosystem link opens Cleanup filtered to it', async ({ page }) => {
  await scan(page)

  await page.getByRole('link', { name: 'Rust', exact: true }).click()

  await expect(page).toHaveURL(/#\/cleanup\?ecosystem=rust$/u)
  await expect(
    page
      .getByRole('table', { name: 'Cleanable folders' })
      .getByRole('checkbox', { name: /^Select \//u }),
  ).toHaveCount(1)
})

test('a failed clean shows in Analysis, and its rule link opens Rules filtered', async ({
  page,
}) => {
  await scan(page)
  await page.getByRole('link', { name: /^Cleanup /u }).click()
  await page.getByRole('button', { name: /^Show the details of .*\/tool\/out$/u }).click()
  await page.getByRole('button', { name: /^Run test -f ok/u }).click()
  await expect(page.getByText('Failed').first()).toBeVisible()

  await page.getByRole('link', { name: /^Analysis/u }).click()
  await page.getByRole('link', { name: 'flaky', exact: true }).first().click()

  await expect(page).toHaveURL(/#\/rules\?q=flaky$/u)
})

test('a new rule is saved to rules.d, and its switch turns it off', async ({ page, ws }) => {
  await page.getByRole('link', { name: /^Rules/u }).click()

  await page.getByRole('button', { name: 'New rule' }).click()
  const field = (name: string) => page.getByRole('textbox', { name, exact: true })
  await field('Id').fill('zig')
  await field('Name').fill('Zig build')
  await field('Ecosystem').fill('zig')
  await field('Marker files').fill('build.zig')
  await field('Artifact folders').fill('zig-out')
  await page.getByRole('button', { name: 'Save rule' }).click()

  const file = join(ws.root, 'config/dclean/rules.d/zig.toml')
  await expect.poll(() => read(file)).toContain('id = "zig"')

  await page.getByRole('tab', { name: /^Other rules/u }).click()
  await page.getByRole('searchbox', { name: 'Filter by rule, path, or command' }).fill('Zig')
  const toggle = page.getByRole('switch', { name: 'Use the rule Zig build' })
  await expect(toggle).toBeChecked()
  await toggle.click()
  await expect(toggle).not.toBeChecked()
  const config = join(ws.root, 'config/dclean/config.toml')
  await expect.poll(() => read(config)).toMatch(/disabled = \[[^\]]*"zig"/u)
})

test('the uninstall plan of an app asks before it moves anything', async ({ page }) => {
  await page.getByRole('link', { name: /^Apps/u }).click()
  await page.getByRole('searchbox', { name: 'Filter by name, id, kind, or path' }).fill('Fixture')
  await page.getByRole('button', { name: 'Show the uninstall plan of Fixture App' }).click()

  await expect(page.getByRole('table', { name: 'Uninstall plan of Fixture App' })).toBeVisible()
  await page.getByRole('button', { name: /^Uninstall/u }).click()
  const dialog = page.getByRole('alertdialog')
  await expect(dialog).toBeVisible()

  await page.keyboard.press('Escape')
  await expect(dialog).toBeHidden()
})

test('after a scan, Tab reaches Review cleanup, and Enter opens it', async ({ page }) => {
  await scan(page)

  await page.keyboard.press('Tab')
  await expect(page.getByRole('link', { name: 'Review cleanup' })).toBeFocused()
  await page.keyboard.press('Enter')

  await expect(page).toHaveURL(/#\/cleanup/u)
})

test('an unreachable server shows a page, and Try again recovers', async ({ page }) => {
  await scan(page)
  await page.route('**/api/**', (route) => route.abort('connectionrefused'))
  await page.reload()
  const retry = page.getByRole('button', { name: 'Try again' })
  await expect(retry).toBeVisible()

  await page.unroute('**/api/**')
  await retry.click()

  await expect(page.getByRole('heading', { name: 'You can get back' })).toBeVisible()
})

base('a scan of a missing folder fails, and a scan after it exists succeeds', async ({ page }) => {
  const ws = makeWorkspace('~/later')
  const server = await startServer(ws)
  try {
    await page.goto(server.url)
    await page.getByRole('button', { name: /^Scan /u }).click()
    await expect(page.getByText(/later/u).first()).toBeVisible()

    mkdirSync(join(ws.root, 'home/later/web/node_modules'), { recursive: true })
    await page
      .getByRole('button', { name: /^(Scan|Rescan|Try again)/u })
      .first()
      .click()

    await expect(page.getByRole('heading', { name: 'You can get back' })).toBeVisible()
  } finally {
    await server.stop()
  }
})
