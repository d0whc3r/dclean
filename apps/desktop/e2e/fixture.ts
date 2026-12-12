import { execFileSync, spawn, type ChildProcess } from 'node:child_process'
import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve as resolvePath } from 'node:path'
import { createInterface } from 'node:readline'

import { test as base, expect, type Page } from '@playwright/test'

/** The `dclean` binary with the built UI embedded: `pnpm run e2e` builds it first. */
const BIN =
  process.env.DCLEAN_BIN ?? resolvePath(import.meta.dirname, '../../../target/debug/dclean')

/** The rules of the test: a clean command that fails until `ok` exists, and one that hangs. */
const RULES = {
  'flaky.toml': `[[rule]]
id = "flaky"
name = "Flaky tool"
ecosystem = "go"
safety = "caution"
markers = ["flaky.mark"]
dirs = ["out"]
clean_cmd = "test -f ok || exit 3; rm -rf out"
command_only = true
`,
  // The journeys never run the real docker or podman.
  'no-engines.toml': `[[rule]]
id = "docker-system-prune"
name = "Docker unused objects"
safety = "safe"
enabled = false

[[rule]]
id = "podman"
name = "Podman unused objects"
safety = "safe"
enabled = false
`,
  'slow.toml': `[[rule]]
id = "slow"
name = "Slow tool"
ecosystem = "python"
safety = "safe"
markers = ["slow.mark"]
dirs = ["cache"]
clean_cmd = "sleep 60"
command_only = true
`,
}

/** Each project: its marker, its artifact folder, and the KiB of the file in the artifact. */
const PROJECTS = [
  { name: 'web', marker: 'package.json', dir: 'node_modules', kib: 256 },
  { name: 'api', marker: 'Cargo.toml', dir: 'target', kib: 512 },
  { name: 'tool', marker: 'flaky.mark', dir: 'out', kib: 64 },
  { name: 'data', marker: 'slow.mark', dir: 'cache', kib: 32 },
] as const

export interface Workspace {
  /** The temporary folder that holds `home` and `config`. */
  root: string
  /** The scanned folder, `~/projects`. */
  projects: string
  /** `~/dupes`: two photos and two documents with the same content, outside the scan. */
  dupes: string
  /** A folder that goes first on the PATH of `dclean`, set by `holdGit`. */
  bin?: string
}

/**
 * Makes the scan wait: `web` becomes a Git repository and `git` sleeps, so the scan stays in the
 * matching phase until the git timeout of dclean or a Stop.
 */
function holdGitIn(ws: Workspace) {
  mkdirSync(join(ws.projects, 'web/.git'))
  const bin = join(ws.root, 'bin')
  write(join(bin, 'git'), '#!/bin/sh\nexec sleep 60\n')
  chmodSync(join(bin, 'git'), 0o755)
  ws.bin = bin
}

/** A HOME with four projects, and the config that scans `scanRoot`. */
export function makeWorkspace(scanRoot = '~/projects'): Workspace {
  const root = mkdtempSync(join(tmpdir(), 'dclean-e2e-'))
  const projects = join(root, 'home/projects')
  for (const p of PROJECTS) {
    const file = join(projects, p.name, p.dir, 'data.bin')
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(join(projects, p.name, p.marker), '{}')
    writeFileSync(file, Buffer.alloc(p.kib * 1024, 1))
  }
  const dupes = join(root, 'home/dupes')
  for (const [path, byte] of [
    ['photos/a.jpg', 2],
    ['backup/a.jpg', 2],
    ['docs/r.pdf', 3],
    ['mail/r.pdf', 3],
  ] as const) {
    mkdirSync(dirname(join(dupes, path)), { recursive: true })
    writeFileSync(join(dupes, path), Buffer.alloc(64 * 1024, byte))
  }
  writeApp(join(root, 'home'))
  const config = join(root, 'config/dclean')
  mkdirSync(join(config, 'rules.d'), { recursive: true })
  writeFileSync(
    join(config, 'config.toml'),
    `[scan]\nroots = ["${scanRoot}"]\n\n[rules]\ndisabled = ${JSON.stringify(hostRules(root))}\n`,
  )
  for (const [file, text] of Object.entries(RULES)) {
    writeFileSync(join(config, 'rules.d', file), text)
  }
  return { root, projects, dupes }
}

/**
 * The built-in rules with an absolute path, such as `/var/log/journal`: they find the caches of
 * the host, so each machine would show other rows. The workspace switches them off.
 */
function hostRules(root: string): string[] {
  const out = execFileSync(BIN, ['rules', '--json'], {
    env: { ...process.env, HOME: join(root, 'home'), XDG_CONFIG_HOME: join(root, 'config') },
  })
  const body: unknown = JSON.parse(out.toString())
  if (
    typeof body !== 'object' ||
    body === null ||
    !('rules' in body) ||
    !Array.isArray(body.rules)
  ) {
    throw new Error(`dclean rules --json has no rules: ${out.toString().slice(0, 200)}`)
  }
  return body.rules.flatMap(hostRuleId)
}

/** The id of `rule` when it is a built-in rule with an absolute path. */
function hostRuleId(rule: unknown): string[] {
  if (typeof rule !== 'object' || rule === null || !('id' in rule) || !('paths' in rule)) {
    return []
  }
  const absolute =
    Array.isArray(rule.paths) &&
    rule.paths.some((path: unknown) => typeof path === 'string' && path.startsWith('/'))
  const builtin = 'origin' in rule && rule.origin === 'builtin'
  return builtin && absolute && typeof rule.id === 'string' ? [rule.id] : []
}

function write(path: string, text: string) {
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, text)
}

/**
 * The apps "Fixture App" and one with a long name, such as a Linux package that names its build
 * options: a bundle in `~/Applications` on macOS, a desktop entry on Linux.
 */
function writeApp(home: string) {
  for (const [id, name] of [
    ['Fixture', 'Fixture App'],
    ['LongName', 'Fixture Imaging Suite (color depth=q16, high dynamic range)'],
  ]) {
    if (process.platform === 'darwin') {
      write(
        join(home, `Applications/${name}.app/Contents/Info.plist`),
        `<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>com.example.${id}</string>
<key>CFBundleName</key><string>${name}</string>
<key>CFBundleShortVersionString</key><string>1.0.0</string>
</dict></plist>`,
      )
      write(join(home, `Library/Caches/com.example.${id}/cache.bin`), 'x'.repeat(4096))
    } else {
      write(
        join(home, `.local/share/applications/${id.toLowerCase()}.desktop`),
        `[Desktop Entry]\nType=Application\nName=${name}\nExec=${id.toLowerCase()}\n`,
      )
    }
  }
}

export interface Server {
  url: string
  stop: () => Promise<void>
}

/** The environment of a `dclean` process on the workspace. */
function envOf(ws: Workspace): NodeJS.ProcessEnv {
  return {
    ...process.env,
    PATH: ws.bin === undefined ? process.env.PATH : `${ws.bin}:${process.env.PATH}`,
    HOME: join(ws.root, 'home'),
    XDG_CONFIG_HOME: join(ws.root, 'config'),
    XDG_DATA_HOME: join(ws.root, 'home/.local/share'),
    XDG_CACHE_HOME: join(ws.root, 'cache'),
  }
}

/** Starts `dclean web` on the workspace and resolves with its URL once the port is bound. */
export function startServer(ws: Workspace): Promise<Server> {
  const child: ChildProcess = spawn(BIN, ['web', '--port', '0', '--no-open'], {
    env: envOf(ws),
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  const stop = () =>
    new Promise<void>((resolve) => {
      if (child.exitCode !== null) {
        resolve()
        return
      }
      child.once('exit', () => resolve())
      child.kill('SIGTERM')
    })
  return new Promise((resolve, reject) => {
    child.once('error', reject)
    child.once('exit', (code) => reject(new Error(`dclean web exited with ${code}`)))
    if (child.stdout === null) {
      reject(new Error('dclean web has no stdout'))
      return
    }
    createInterface({ input: child.stdout }).on('line', (line) => {
      const url = /dclean web: (\S+)/u.exec(line)?.[1]
      if (url !== undefined) {
        resolve({ url, stop })
      }
    })
  })
}

/**
 * Calls one tool of `dclean mcp` on the workspace as an MCP client does, and resolves with the
 * JSON-RPC line of its result. The server must be on in config.toml.
 */
export function callMcpTool(ws: Workspace, tool: string): Promise<string> {
  const child = spawn(BIN, ['mcp'], { env: envOf(ws), stdio: ['pipe', 'pipe', 'inherit'] })
  const send = (message: object) => child.stdin?.write(`${JSON.stringify(message)}\n`)
  return new Promise((resolve, reject) => {
    child.once('error', reject)
    child.once('exit', (code) => reject(new Error(`dclean mcp exited with ${code}`)))
    if (child.stdout === null) {
      reject(new Error('dclean mcp has no stdout'))
      return
    }
    createInterface({ input: child.stdout }).on('line', (line) => {
      const message: unknown = JSON.parse(line)
      const id =
        typeof message === 'object' && message !== null && 'id' in message ? message.id : null
      if (id === 1) {
        send({ jsonrpc: '2.0', method: 'notifications/initialized' })
        send({ jsonrpc: '2.0', id: 2, method: 'tools/call', params: { name: tool, arguments: {} } })
      } else if (id === 2) {
        resolve(line)
        child.stdin?.end()
      }
    })
    send({
      jsonrpc: '2.0',
      id: 1,
      method: 'initialize',
      params: {
        protocolVersion: '2025-06-18',
        capabilities: {},
        clientInfo: { name: 'dclean-e2e', version: '1' },
      },
    })
  })
}

/** Each test gets its own workspace and server, and opens the UI on the Overview. */
export const test = base.extend<{ holdGit: boolean; ws: Workspace; server: Server }>({
  holdGit: [false, { option: true }],
  ws: async ({ holdGit }, provide) => {
    const ws = makeWorkspace()
    if (holdGit) {
      holdGitIn(ws)
    }
    await provide(ws)
    rmSync(ws.root, { recursive: true, force: true })
  },
  server: [
    async ({ ws, page }, provide) => {
      const server = await startServer(ws)
      await page.goto(server.url)
      await provide(server)
      await server.stop()
    },
    { auto: true },
  ],
})

/** Runs the scan from the empty Overview and waits for its totals. */
export async function scan(page: Page) {
  await page.getByRole('button', { name: /^Scan /u }).click()
  await expect(page.getByRole('heading', { name: 'You can get back' })).toBeVisible()
}
