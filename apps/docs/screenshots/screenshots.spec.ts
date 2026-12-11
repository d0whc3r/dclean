// Starts `dclean web` on a fixture tree with fixed sizes and dates, and writes a screenshot of
// each main tab to src/assets/screenshots. HOME also points into the fixture, so the Tool caches
// tab shows fixture caches and never the caches of this machine.
import { type ChildProcess, spawn } from 'node:child_process'
import { mkdirSync, realpathSync, rmSync, utimesSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { createInterface } from 'node:readline'

import { expect, type Page, test } from '@playwright/test'

const bin = resolve(import.meta.dirname, '../../../target/release/dclean')
const out = resolve(import.meta.dirname, '../src/assets/screenshots')
// A fixed real path (no symlink), so the paths in the screenshots are the same on each run.
const home = join(realpathSync('/tmp'), 'dclean-screenshots')
const projects = join(home, 'projects')
const MB = 1024 * 1024
const date = new Date('2026-01-15T10:00:00Z')

// Each entry is a file and its size in MB. Size 0 makes a small text file.
const fixture: Record<string, number> = {
  'projects/api-server/Cargo.toml': 0,
  'projects/api-server/src/main.rs': 0,
  'projects/api-server/target/debug/api-server': 96,
  'projects/api-server/target/debug/deps/libtokio.rlib': 64,
  'projects/web-app/package.json': 0,
  'projects/web-app/node_modules/next/dist/server.js': 72,
  'projects/web-app/node_modules/react-dom/index.js': 24,
  'projects/web-app/.next/cache/webpack.pack': 24,
  'projects/ml-notebook/pyproject.toml': 0,
  'projects/ml-notebook/.venv/lib/torch.so': 64,
  'projects/ml-notebook/data/train.parquet': 48,
  'projects/android-app/build.gradle': 0,
  'projects/android-app/build/outputs/app.apk': 40,
  'projects/docs-site/package.json': 0,
  'projects/docs-site/node_modules/astro/index.js': 32,
  '.npm/_cacache/content-v2/sha512.bin': 40,
  '.cargo/registry/cache/index.crate': 72,
  '.gradle/caches/modules-2/files.jar': 28,
}

function makeFixture() {
  rmSync(home, { recursive: true, force: true })
  // Not zeros, so a file system that compresses or skips zero blocks still allocates the size.
  const block = Buffer.alloc(16 * MB, 1)
  const dirs = new Set<string>()
  for (const [rel, mb] of Object.entries(fixture)) {
    const file = join(home, rel)
    mkdirSync(dirname(file), { recursive: true })
    for (let d = dirname(file); d.startsWith(home); d = dirname(d)) {
      dirs.add(d)
    }
    writeFileSync(file, mb === 0 ? `# ${rel}\n` : '')
    for (let left = mb * MB; left > 0; left -= block.length) {
      writeFileSync(file, block.subarray(0, Math.min(left, block.length)), { flag: 'a' })
    }
    utimesSync(file, date, date)
  }
  // The deepest folders first, so a parent keeps its date after its children change.
  for (const d of [...dirs].toSorted((a, b) => b.length - a.length)) {
    utimesSync(d, date, date)
  }
  const config = join(home, '.config', 'dclean')
  mkdirSync(config, { recursive: true })
  writeFileSync(join(config, 'config.toml'), `[scan]\nroots = [${JSON.stringify(projects)}]\n`)
}

let server: ChildProcess | undefined
let url: URL

async function api(command: string, body: unknown): Promise<unknown> {
  const response = await fetch(new URL(`/api/${command}`, url), {
    method: 'POST',
    headers: {
      Authorization: `Bearer ${url.searchParams.get('token') ?? ''}`,
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(body),
  })
  expect(response.ok, `${command}: ${await response.clone().text()}`).toBe(true)
  const value: unknown = await response.json()
  return value
}

test.beforeAll(async () => {
  makeFixture()
  const child = spawn(bin, ['web', '--no-open', '--port', '0'], {
    env: { ...process.env, HOME: home, XDG_CONFIG_HOME: join(home, '.config') },
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  server = child
  for await (const line of createInterface({ input: child.stdout })) {
    const match = /dclean web: (\S+)/u.exec(line)
    if (match) {
      url = new URL(match[1])
      break
    }
  }
  await api('start_scan', { root: projects })
  await expect
    .poll(async () => {
      const state = await api('get_state', {})
      return typeof state === 'object' && state !== null && 'scanning' in state && state.scanning
    })
    .toBe(false)
})

test.afterAll(() => {
  server?.kill()
})

// Each tab gets a screenshot in each theme: <name>-dark.png and <name>-light.png. `text` is a
// text that shows once the tab has its data.
const tabs = [
  { name: 'overview', hash: '#/', text: 'api-server' },
  { name: 'explorer', hash: '#/explorer', text: 'api-server' },
  { name: 'cleanup', hash: '#/cleanup', text: 'node_modules' },
  { name: 'caches', hash: '#/caches', text: 'npm cache' },
  { name: 'rules', hash: '#/rules', text: 'Cargo' },
  { name: 'protected', hash: '#/protected', text: 'Protected' },
  { name: 'history', hash: '#/history', text: '.next' },
  { name: 'analysis', hash: '#/analysis', text: 'Analysis' },
  { name: 'duplicates', hash: '#/duplicates', text: 'Duplicates' },
  { name: 'apps', hash: '#/apps', text: 'Filter by name' },
  { name: 'mcp', hash: '#/mcp', text: 'MCP' },
]

/** Deletes one fixture artifact, so the History and Analysis tabs have a cleanup to show. */
async function cleanOnce() {
  const path = join(projects, 'web-app', '.next')
  await api('start_jobs', { items: [{ path, action: 'delete' }] })
  await expect
    .poll(async () => {
      const jobs = await api('list_jobs', {})
      return Array.isArray(jobs) && jobs.some((j: { state: string }) => j.state === 'done')
    })
    .toBe(true)
}

async function shoot(page: Page, tab: (typeof tabs)[number], theme: 'dark' | 'light') {
  await page.emulateMedia({ colorScheme: theme })
  // The URL keeps `?token=`, which the UI reads before the router reads the hash.
  await page.goto(new URL(tab.hash, url).href)
  if (tab.name === 'apps') {
    // Only the system apps of the OS, never the apps that the user installed.
    await page.getByRole('button', { name: 'User', exact: true }).click()
    await page.getByRole('button', { name: 'Admin', exact: true }).click()
    await page.getByRole('button', { name: 'System (protected)' }).click()
    await expect(page.getByText('/System/Applications/').first()).toBeVisible()
    await expect(page.getByText('measuring the sizes')).toHaveCount(0, { timeout: 60_000 })
  } else {
    await expect(page.getByText(tab.text).filter({ visible: true }).first()).toBeVisible()
  }
  await page.screenshot({ path: join(out, `${tab.name}-${theme}.png`), animations: 'disabled' })
}

for (const tab of tabs) {
  test(tab.name, async ({ page }) => {
    if (tab.name === 'history') {
      await cleanOnce()
    }
    await shoot(page, tab, 'dark')
    await shoot(page, tab, 'light')
  })
}
