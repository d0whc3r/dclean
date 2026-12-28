import { existsSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { expect, type Page } from '@playwright/test'

import { scan, test } from './fixture'

/** The rows that an action can reach: a cleaned folder keeps its row, disabled. */
function rows(page: Page) {
  return page
    .getByRole('table', { name: 'Cleanable folders' })
    .locator('[role=row]:not([aria-disabled=true])')
    .filter({ has: page.getByRole('checkbox', { name: /^Select \//u }) })
}

async function openCleanup(page: Page) {
  await scan(page)
  await page.getByRole('link', { name: /^Cleanup /u }).click()
  await expect(rows(page)).toHaveCount(4)
}

/** Shows `folder` in the inspector. */
async function inspect(page: Page, folder: string) {
  await page
    .getByRole('button', { name: new RegExp(`^Show the details of .*/${folder}$`, 'u') })
    .click()
}

async function pick(page: Page, combobox: string, option: string) {
  await page.getByRole('combobox', { name: combobox }).click()
  await page.getByRole('option', { name: option }).click()
}

test('the filters narrow the list by text, safety, ecosystem, and size', async ({ page }) => {
  await openCleanup(page)
  const search = page.getByRole('searchbox', { name: 'Filter by path or project' })

  await search.fill('web')
  await expect(rows(page)).toHaveCount(1)
  await search.fill('')

  await page.getByRole('button', { name: /^Safe /u }).click()
  await expect(rows(page)).toHaveCount(1)
  await expect(rows(page)).toContainText('Flaky tool')
  await page.getByRole('button', { name: /^Safe /u }).click()

  await pick(page, 'Ecosystem', 'Rust')
  await expect(rows(page)).toHaveCount(1)
  await expect(rows(page)).toContainText('Rust (Cargo)')
  await pick(page, 'Ecosystem', 'All ecosystems')

  await pick(page, 'Minimum size', '100 MiB or more')
  await expect(rows(page)).toHaveCount(0)
})

// The Status column folds at 1280 px and shows at 1686 px.
for (const width of [1280, 1686]) {
  test(`at ${width} px, a move to the Trash disables the row in its place and updates the counter`, async ({
    page,
    ws,
  }) => {
    await page.setViewportSize({ width, height: 900 })
    // ponytail: on macOS the trash crate uses the Trash of the real user, not the temporary HOME;
    // the moved folder is a 256 KiB fixture. CI runs the suite on Linux, inside the HOME.
    await openCleanup(page)
    await inspect(page, 'web/node_modules')
    const list = page.getByRole('table', { name: 'Cleanable folders' }).locator('[role=row]')
    const tops = async () => {
      const boxes = await Promise.all((await list.all()).map((row) => row.boundingBox()))
      return boxes.map((box) => box?.y)
    }
    const before = await tops()

    await page.getByRole('button', { name: 'Move to Trash' }).click()

    await expect(rows(page)).toHaveCount(3)
    await expect(page.getByRole('link', { name: /^Cleanup 3/u })).toBeVisible()
    const gone = list.filter({ hasText: 'In the Trash' })
    await expect(gone).toHaveAttribute('aria-disabled', 'true')
    expect(await tops()).toEqual(before)
    expect(existsSync(join(ws.projects, 'web/node_modules'))).toBe(false)

    await page.getByRole('searchbox', { name: 'Filter by path or project' }).fill('/')
    await expect(gone).toHaveCount(0)
  })
}

test('a permanent delete asks first, and Cancel keeps the folder', async ({ page, ws }) => {
  await openCleanup(page)
  await inspect(page, 'api/target')
  const dialog = page.getByRole('alertdialog', { name: 'Delete permanently?' })

  await page.getByRole('button', { name: 'Delete permanently' }).click()
  await dialog.getByRole('button', { name: 'Cancel' }).click()
  await expect(dialog).toBeHidden()
  expect(existsSync(join(ws.projects, 'api/target'))).toBe(true)

  await page.getByRole('button', { name: 'Delete permanently' }).click()
  await dialog.getByRole('button', { name: 'Delete permanently' }).click()
  await expect(rows(page)).toHaveCount(3)
  expect(existsSync(join(ws.projects, 'api/target'))).toBe(false)
})

test('a failing clean command shows the failure, and a retry cleans the folder', async ({
  page,
  ws,
}) => {
  await openCleanup(page)
  await inspect(page, 'tool/out')
  const run = page.getByRole('button', { name: /^Run test -f ok/u })

  await run.click()
  await expect(rows(page).filter({ hasText: 'Flaky tool' })).toContainText('Failed')
  expect(existsSync(join(ws.projects, 'tool/out'))).toBe(true)

  writeFileSync(join(ws.projects, 'tool/ok'), '')
  await run.click()
  await expect(rows(page)).toHaveCount(3)
  expect(existsSync(join(ws.projects, 'tool/out'))).toBe(false)
})

test('Cancel in the Jobs panel stops a running clean command', async ({ page }) => {
  await openCleanup(page)
  await inspect(page, 'data/cache')

  await page.getByRole('button', { name: 'Run sleep 60' }).click()
  await page.getByRole('button', { name: /^Jobs/u }).click()
  const jobs = page.getByRole('list', { name: 'Jobs, newest first' })
  await jobs.getByRole('button', { name: /^Cancel the job of .*data\/cache$/u }).click()

  await expect(jobs).toContainText('Cancelled')
  await page.keyboard.press('Escape')
  await expect(rows(page)).toHaveCount(4)
})
