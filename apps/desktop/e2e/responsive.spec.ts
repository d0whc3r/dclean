import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { expect, type Page } from '@playwright/test'

import { scan, test, type Workspace } from './fixture'

/** The smallest height of a table scroll box, as `fill-height.ts` sets it. */
const MIN_TABLE_HEIGHT = 288

type Ready = ['heading' | 'table' | 'grid', string]

/** Each section by its path, with the role and the name of what shows once it has loaded. */
const SECTIONS: { path: string; ready: Ready }[] = [
  { path: '/', ready: ['heading', 'You can get back'] },
  { path: '/explorer', ready: ['table', 'Folders and files, largest first'] },
  { path: '/cleanup', ready: ['table', 'Cleanable folders'] },
  { path: '/caches', ready: ['heading', 'Tool caches'] },
  { path: '/apps', ready: ['table', 'Installed apps'] },
  { path: '/rules', ready: ['table', 'Rules'] },
  { path: '/protected', ready: ['heading', 'Protected paths'] },
  { path: '/history', ready: ['table', 'Cleanups'] },
  { path: '/analysis', ready: ['heading', 'Analysis'] },
  { path: '/duplicates', ready: ['heading', 'Duplicates'] },
  { path: '/mcp', ready: ['heading', 'No MCP call yet'] },
]

const WIDTHS = [1440, 1024, 760] as const

/**
 * What breaks the layout of the page now: a horizontal page scroll, a cut text without a tooltip,
 * and a control that is out of the window or clipped by a box, or that Tab cannot reach. The e2e
 * files build without the DOM types, so the page code is a string.
 */
function problems(page: Page): Promise<string[]> {
  return page.evaluate(`(() => {
    const found = []
    const doc = document.documentElement
    if (doc.scrollWidth > doc.clientWidth) {
      found.push('the page scrolls sideways: ' + doc.scrollWidth + ' > ' + doc.clientWidth)
    }
    const shown = (el) => {
      const box = el.getBoundingClientRect()
      return box.width > 1 && box.height > 1 && getComputedStyle(el).visibility !== 'hidden'
    }
    for (const el of document.querySelectorAll('body *')) {
      if (!shown(el) || el.closest('[role="dialog"]')) continue
      const style = getComputedStyle(el)
      const cut = style.textOverflow === 'ellipsis' && el.scrollWidth > el.clientWidth + 1
      if (cut && el.closest('[title]') === null) {
        found.push('cut text without a tooltip: ' + el.textContent.slice(0, 60))
      }
    }
    const controls = document.querySelectorAll('header button, nav a, nav button, main a[href], main button, main input, main [role="checkbox"], main [role="switch"]')
    for (const el of controls) {
      if (!shown(el) || el.closest('[role="dialog"]')) continue
      const name = el.getAttribute('aria-label') || el.textContent.trim().slice(0, 40)
      const box = el.getBoundingClientRect()
      if (box.left < -1 || box.right > doc.clientWidth + 1) {
        found.push('out of the window: ' + name)
        continue
      }
      for (let up = el.parentElement; up !== null; up = up.parentElement) {
        if (getComputedStyle(up).overflowX === 'visible') continue
        const outer = up.getBoundingClientRect()
        if (box.left < outer.left - 1 || box.right > outer.right + 1) {
          found.push('clipped: ' + name)
          break
        }
      }
      // A group with a roving focus, such as a toggle group, keeps one member in the Tab order.
      const group = el.closest('[role="grid"], [role="group"], [role="radiogroup"], [role="tablist"], [role="toolbar"]')
      const roving = group !== null && [group, ...group.querySelectorAll('*')].some((other) => other.tabIndex >= 0)
      if (el.tabIndex < 0 && !el.disabled && el.getAttribute('aria-disabled') !== 'true' && !roving) {
        found.push('not reachable with Tab: ' + name)
      }
    }
    return found
  })()`)
}

/** Opens `path` and waits for what shows once it has loaded. */
async function open(page: Page, url: string, path: string, [role, name]: Ready) {
  await page.goto(`${url.split('#')[0]}#${path}`)
  await expect(page.getByRole(role, { name, exact: true }).first()).toBeVisible()
}

/** Records one failed cleanup, so History and Analysis have a row. */
async function failOneClean(page: Page) {
  await page.getByRole('button', { name: /^Show the details of .*\/tool\/out$/u }).click()
  await page.getByRole('button', { name: /^Run test -f ok/u }).click()
  await expect(page.getByText('Failed').first()).toBeVisible()
  await page.keyboard.press('Escape')
}

for (const width of WIDTHS) {
  for (const { path, ready } of SECTIONS) {
    test(`${path} fits a window of ${width} px`, async ({ page, server }) => {
      await page.setViewportSize({ width, height: 900 })
      await scan(page)
      if (path === '/history' || path === '/analysis') {
        await open(page, server.url, '/cleanup', ['table', 'Cleanable folders'])
        await failOneClean(page)
      }

      await open(page, server.url, path, ready)

      await expect.poll(() => problems(page)).toEqual([])
    })
  }
}

test('at 760 px, the tabs fold into a menu that opens each section', async ({ page }) => {
  await page.setViewportSize({ width: 760, height: 900 })
  const menu = page.getByRole('navigation', { name: 'Sections' }).getByRole('button')
  await expect(menu).toHaveText(/Overview/u)

  await menu.click()
  await page.getByRole('link', { name: /^Rules/u }).click()

  await expect(page).toHaveURL(/#\/rules$/u)
  await expect(menu).toHaveText(/Rules/u)
})

test('at 760 px, Cleanup shows cards, and a card opens the inspector as a drawer', async ({
  page,
}) => {
  await page.setViewportSize({ width: 760, height: 900 })
  await scan(page)
  await page.getByRole('button', { name: /^Sections/u }).click()
  await page.getByRole('link', { name: /^Cleanup/u }).click()
  const table = page.getByRole('table', { name: 'Cleanable folders' })
  // The columns fold into each card; their sort buttons stay on a second header line.
  await expect(table).toHaveAttribute('data-layout', 'cards')
  const card = table.getByRole('row').filter({ hasText: /\/web\/node_modules/u })
  await expect(card).toContainText('RuleNode.js')
  await expect(card).toContainText('SafetySafe')

  await card.getByRole('button', { name: /^Show the details of /u }).focus()
  await page.keyboard.press('Enter')

  const drawer = page.getByRole('dialog', { name: 'Selected item' })
  await expect(drawer).toBeVisible()
  await expect(drawer.getByRole('button', { name: /^Move to Trash/u })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(drawer).toBeHidden()
})

test('at 760 px, the Rules cards keep the selection and the sort by keyboard', async ({
  page,
  server,
}) => {
  await page.setViewportSize({ width: 760, height: 900 })
  await open(page, server.url, '/rules', ['table', 'Rules'])
  const table = page.getByRole('table', { name: 'Rules' })
  const select = table.getByRole('checkbox', { name: /^Select the rule /u }).first()
  await select.focus()
  await page.keyboard.press('Space')
  await expect(select).toBeChecked()

  const first = table.getByRole('row').nth(1)
  const before = await first.textContent()
  await table.getByRole('button', { name: 'Safety', exact: true }).focus()
  await page.keyboard.press('Enter')
  await expect(first).not.toHaveText(before ?? '')
})

for (const width of [...WIDTHS, 1280]) {
  test(`the Explorer list shows the folder names at ${width} px`, async ({ page, server }) => {
    await page.setViewportSize({ width, height: 900 })
    await scan(page)
    await open(page, server.url, '/explorer', ['table', 'Folders and files, largest first'])
    const grid = page.getByRole('table', { name: 'Folders and files, largest first' })
    await expect(grid.getByText('api', { exact: true })).toBeVisible()
    const name = await grid.getByRole('columnheader', { name: 'Name' }).boundingBox()
    expect(name?.width).toBeGreaterThan(160)
  })
}

for (const width of WIDTHS) {
  test(`the MCP setup shows its command and its JSON without clipping at ${width} px`, async ({
    page,
    server,
  }) => {
    await page.setViewportSize({ width, height: 900 })
    await open(page, server.url, '/mcp', ['heading', 'No MCP call yet'])
    await expect(page.locator('pre').first()).toBeVisible()
    const clipped = await page.evaluate(`[...document.querySelectorAll('pre')].filter((pre) => {
      const card = pre.closest('[data-slot="card"]').getBoundingClientRect()
      const box = pre.getBoundingClientRect()
      return pre.scrollWidth > pre.clientWidth + 1 || box.right > card.right + 1
    }).length`)
    expect(clipped).toBe(0)
  })
}

for (const width of WIDTHS) {
  test(`a table fills the window height, or keeps its minimum, at ${width} px`, async ({
    page,
    server,
  }) => {
    await page.setViewportSize({ width, height: 900 })
    await open(page, server.url, '/rules', ['table', 'Rules'])
    const box = page.locator('[role="table"][aria-label="Rules"] > [role="presentation"]')
    await expect
      .poll(async () => {
        const rect = await box.boundingBox()
        if (rect === null) {
          return 'no scroll box'
        }
        const fills = 900 - (rect.y + rect.height) < 120
        return fills || Math.round(rect.height) === MIN_TABLE_HEIGHT ? 'fits' : 'too short'
      })
      .toBe('fits')
  })
}

test.describe('while a scan runs', () => {
  test.use({ holdGit: true })

  test('at 760 px, the top bar keeps the Stop button, and Tab reaches it', async ({ page }) => {
    await page.setViewportSize({ width: 760, height: 900 })
    await page.getByRole('button', { name: /^Scan /u }).click()
    const stop = page.getByRole('banner').getByRole('button', { name: 'Stop', exact: true })
    await expect(stop).toBeInViewport()
    await expect.poll(() => problems(page)).toEqual([])

    await page.getByRole('button', { name: /^Change the folder to scan/u }).focus()
    await page.keyboard.press('Tab')
    await expect(stop).toBeFocused()
    await page.keyboard.press('Enter')
    await expect(stop).toBeHidden()
  })
})

/** A path long enough to be cut in a card at 760 px. */
const LONG =
  'a-folder-with-a-rather-long-name/another-folder-with-a-long-name/one-more-long-folder/tool'

function addProject(ws: Workspace, path: string) {
  const dir = join(ws.projects, path)
  mkdirSync(join(dir, 'out'), { recursive: true })
  writeFileSync(join(dir, 'flaky.mark'), '{}')
  writeFileSync(join(dir, 'out/data.bin'), Buffer.alloc(1024, 1))
}

/** Whether the path of the long project shows an ellipsis now. */
function longPathCut(page: Page): Promise<boolean> {
  return page.evaluate(`[...document.querySelectorAll('[title$="${LONG}/out"] *')].some((el) =>
    getComputedStyle(el).textOverflow === 'ellipsis' && el.scrollWidth > el.clientWidth + 1)`)
}

const LONG_DETAILS = new RegExp(`^Show the details of .*${LONG}/out$`, 'u')

test('at 760 px, a Cleanup card shows its whole path while the focus is in it', async ({
  page,
  server,
  ws,
}) => {
  addProject(ws, LONG)
  await page.setViewportSize({ width: 760, height: 900 })
  await scan(page)
  await open(page, server.url, '/cleanup', ['table', 'Cleanable folders'])
  await expect.poll(() => longPathCut(page)).toBe(true)

  await page.getByRole('button', { name: LONG_DETAILS }).focus()

  await expect.poll(() => longPathCut(page)).toBe(false)
})

test('at 760 px, a History path takes the focus and then shows in full', async ({
  page,
  server,
  ws,
}) => {
  addProject(ws, LONG)
  await page.setViewportSize({ width: 760, height: 900 })
  await scan(page)
  await open(page, server.url, '/cleanup', ['table', 'Cleanable folders'])
  await page.getByRole('button', { name: LONG_DETAILS }).click()
  await page.getByRole('button', { name: /^Run test -f ok/u }).click()
  await expect(page.getByText('Failed').first()).toBeVisible()
  await page.keyboard.press('Escape')
  await open(page, server.url, '/history', ['table', 'Cleanups'])
  await expect.poll(() => longPathCut(page)).toBe(true)

  await page.locator(`[title$="${LONG}/out"]`).first().focus()

  await expect.poll(() => longPathCut(page)).toBe(false)
})

test('at 760 px, Cleanup grouped by project fits the window', async ({ page, server }) => {
  await page.setViewportSize({ width: 760, height: 900 })
  await scan(page)
  await open(page, server.url, '/cleanup', ['table', 'Cleanable folders'])
  await page.getByRole('combobox', { name: 'Group by' }).click()
  await page.getByRole('option', { name: 'Group by project' }).click()
  await expect(page.getByRole('button', { name: 'Collapse all groups' })).toBeVisible()

  await expect.poll(() => problems(page)).toEqual([])
})

test('at 760 px, Duplicates with a found group fits the window', async ({ page, server, ws }) => {
  await page.setViewportSize({ width: 760, height: 900 })
  await open(page, server.url, '/duplicates', ['heading', 'Duplicates'])
  await page.getByRole('textbox', { name: 'Folder', exact: true }).fill(ws.dupes)
  await page.getByLabel('Smallest file, MiB').fill('0')
  await page.getByRole('button', { name: 'Find duplicates' }).click()
  const groups = page.getByRole('region', { name: 'Duplicate groups' })
  await expect(groups.getByRole('checkbox', { name: /^Select \//u })).toHaveCount(4)

  await expect.poll(() => problems(page)).toEqual([])
})

test('at 760 px, Protected with one exclusion fits the window', async ({ page, server, ws }) => {
  addProject(ws, LONG)
  await page.setViewportSize({ width: 760, height: 900 })
  await open(page, server.url, '/protected', ['heading', 'Protected paths'])
  await page.getByRole('textbox', { name: 'Path', exact: true }).fill(`${ws.projects}/${LONG}`)
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Save' }).click()
  await expect(page.getByText(/one-more-long-folder\/tool$/u).first()).toBeVisible()

  await expect.poll(() => problems(page)).toEqual([])
})

test('Cleanup fits the list and inspector on resize and selection', async ({ page, ws }) => {
  // The artifact guard needs a real repository to allow bulk selection.
  // oxlint-disable-next-line sonarjs/no-os-command-from-path
  execFileSync('git', ['init', '-q', ws.projects])
  for (let i = 0; i < 24; i += 1) {
    addProject(ws, `project-${i}`)
  }
  await scan(page)
  await page.getByRole('link', { name: /^Cleanup /u }).click()
  const box = page.locator('[role="table"] > [role="presentation"]')
  const inspector = page.getByRole('region', { name: 'Selected item' })

  async function checkHeight(height: number) {
    await page.setViewportSize({ width: 1280, height })
    await expect
      .poll(async () => {
        const panels = await Promise.all([box.boundingBox(), inspector.boundingBox()])
        return panels.map((rect) => rect && height - Math.round(rect.y + rect.height))
      })
      .toEqual([24, 24])
  }

  await checkHeight(720)
  await checkHeight(1000)
  const fullHeight = (await box.boundingBox())?.height ?? 0
  await page.getByRole('checkbox', { name: 'Select all shown' }).click()
  const clear = page.getByRole('button', { name: 'Clear', exact: true })
  await expect.poll(async () => (await box.boundingBox())?.height).toBeLessThan(fullHeight)
  await clear.click()
  await checkHeight(1000)
})
