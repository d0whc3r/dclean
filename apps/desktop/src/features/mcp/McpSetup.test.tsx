// @vitest-environment happy-dom
import type { McpClient, McpStats, McpStatus } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { McpSetup } from './McpSetup'

const BIN = '/home/me/.local/bin/dclean'

const CLIENTS: McpClient[] = [
  {
    id: 'claude-code',
    name: 'Claude Code',
    docs_url: 'https://code.claude.com/docs/en/mcp',
    command: `claude mcp add --transport stdio --scope user dclean -- ${BIN} mcp`,
    file: {
      macos_path: '~/.claude.json',
      linux_path: '~/.claude.json',
      format: 'json',
      scope: 'user',
      snippet: '{ "mcpServers": {} }',
      writable: false,
    },
    detected: { state: 'no_file', path: '/home/me/.claude.json', reason: null },
  },
  {
    id: 'cursor',
    name: 'Cursor',
    docs_url: 'https://cursor.com/docs/mcp',
    command: null,
    file: {
      macos_path: '~/.cursor/mcp.json',
      linux_path: '~/.cursor/mcp.json',
      format: 'json',
      scope: 'user',
      snippet: `{\n  "mcpServers": {\n    "dclean": { "command": "${BIN}", "args": ["mcp"] }\n  }\n}`,
      writable: true,
    },
    detected: { state: 'not_registered', path: '/home/me/.cursor/mcp.json', reason: null },
  },
  {
    id: 'codex',
    name: 'Codex CLI',
    docs_url: 'https://developers.openai.com/codex/mcp',
    command: `codex mcp add dclean -- ${BIN} mcp`,
    file: null,
    detected: { state: 'registered', path: '/home/me/.codex/config.toml', reason: null },
  },
]

const PLAN = {
  client: 'cursor',
  path: '/home/me/.cursor/mcp.json',
  diff: ` {\n   "mcpServers": {\n+    "dclean": { "command": "${BIN}", "args": ["mcp"] },`,
  backup: '/home/me/.cursor/mcp.json.dclean-backup',
}

const STATUS: McpStatus = {
  config: { enabled: false, allow_trash: false, gui_link: true },
  register_command: CLIENTS[0]?.command ?? '',
  binary: BIN,
  link_live: false,
}

const NO_CALLS: McpStats = {
  calls: 0,
  errors: 0,
  trashed_bytes: 0,
  last_call: null,
  tools: [],
  by_day: [],
}

const api = vi.hoisted(() => ({
  mcpClients: vi.fn(),
  planMcpClientWrite: vi.fn(),
  writeMcpClient: vi.fn(),
}))
vi.mock('@dclean/api', () => ({ api }))
const toast = vi.hoisted(() => vi.fn())
vi.mock('sonner', () => ({ toast }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

async function render(status: McpStatus = STATUS, stats: McpStats = NO_CALLS) {
  api.mcpClients.mockResolvedValue(CLIENTS)
  api.planMcpClientWrite.mockResolvedValue(PLAN)
  api.writeMcpClient.mockResolvedValue(PLAN)
  const host = document.createElement('div')
  document.body.append(host)
  act(() => {
    createRoot(host).render(
      <QueryClientProvider client={new QueryClient()}>
        <McpSetup status={status} stats={stats} />
      </QueryClientProvider>,
    )
  })
  // The reads resolve after the first render; a loaded machine can take longer than a tick.
  await vi.waitFor(async () => {
    await act(async () => {
      await new Promise((resolve) => {
        setTimeout(resolve, 20)
      })
    })
    expect(document.body.textContent).not.toContain('Reading the config files')
  })
}

function steps(): string[] {
  return [...document.querySelectorAll('ol > li')].map((li) => li.textContent)
}

function addStep(): Element {
  return document.querySelectorAll('ol > li')[2] ?? document.body
}

function button(name: string, root: ParentNode = document): HTMLButtonElement {
  const found = [...root.querySelectorAll('button')].find((b) =>
    b.textContent.trim().startsWith(name),
  )
  if (found === undefined) {
    throw new Error(`no button ${name}: ${document.body.textContent}`)
  }
  return found
}

function click(element: HTMLElement) {
  act(() => {
    element.click()
  })
}

afterEach(() => {
  document.body.innerHTML = ''
  vi.clearAllMocks()
})

describe('McpSetup', () => {
  it('shows the four steps with their state', async () => {
    await render()

    const [server, pick, add, check] = steps()
    expect(server).toContain('1. Turn on the server')
    expect(server).toContain('To do')
    expect(pick).toContain('2. Pick the client')
    expect(add).toContain('3. Add dclean')
    expect(add).toContain('Done')
    expect(check).toContain('No call yet.')
    expect(check).toContain('To do')

    document.body.innerHTML = ''
    const last = {
      id: 1,
      at: '2026-12-07T10:00:00Z',
      tool: 'list_rules',
      args: '',
      ok: true,
      error: null,
      trashed_bytes: 0,
    }
    await render(
      { ...STATUS, config: { ...STATUS.config, enabled: true } },
      { ...NO_CALLS, calls: 1, last_call: last },
    )
    const [on, , , connected] = steps()
    expect(on).toContain('Done')
    expect(connected).toContain('Done')
    expect(connected).toMatch(/The last call was list_rules on .+\./u)
  })

  it('notes a bare binary name in the step that adds dclean', async () => {
    await render()
    expect(steps()[2]).not.toContain('cannot find the full path')

    document.body.innerHTML = ''
    await render({ ...STATUS, binary: 'dclean' })
    expect(steps()[2]).toContain('dclean cannot find the full path of the dclean CLI')
  })

  it('picks a client with its Detected state and copies its command and snippet', async () => {
    const writeText = vi.fn(() => Promise.resolve())
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    await render()

    const picker = document.querySelector('[role="group"][aria-label="MCP client"]')
    expect(picker?.textContent).toContain('Codex CLIAdded')
    expect(picker?.textContent).toContain('CursorNot added')
    expect(picker?.textContent).toContain('Claude CodeNo config file')
    // The client that has dclean is picked first.
    expect(button('Codex CLI').getAttribute('aria-pressed')).toBe('true')

    click(button('Claude Code'))
    expect(steps()[2]).toContain('No config file: /home/me/.claude.json.')
    click(button('Copy', addStep()))
    await vi.waitFor(() => {
      expect(writeText).toHaveBeenCalledWith(CLIENTS[0]?.command)
    })

    click(button('Cursor'))
    click(button('Copy', addStep()))
    await vi.waitFor(() => {
      expect(writeText).toHaveBeenCalledWith(CLIENTS[1]?.file?.snippet)
    })
  })

  it('shows the diff before Add to this client writes, and Cancel writes nothing', async () => {
    await render()
    click(button('Claude Code'))
    expect(document.body.textContent).not.toContain('Add to this client')

    click(button('Cursor'))
    click(button('Add to this client'))
    await vi.waitFor(() => {
      expect(document.querySelector('[role="alertdialog"]')).not.toBeNull()
    })
    expect(api.planMcpClientWrite).toHaveBeenCalledWith('cursor')
    const dialog = document.querySelector('[role="alertdialog"]') ?? document
    expect(dialog.querySelector('[aria-label="Diff"]')?.textContent).toBe(PLAN.diff)
    expect(dialog.textContent).toContain('mcp.json.dclean-backup')
    click(button('Cancel', dialog))
    await vi.waitFor(() => {
      expect(document.querySelector('[role="alertdialog"]')).toBeNull()
    })
    expect(api.writeMcpClient).not.toHaveBeenCalled()

    click(button('Add to this client'))
    await vi.waitFor(() => {
      expect(document.querySelector('[role="alertdialog"]')).not.toBeNull()
    })
    click(button('Write the change', document.querySelector('[role="alertdialog"]') ?? document))
    await vi.waitFor(() => {
      expect(api.writeMcpClient).toHaveBeenCalledWith('cursor', PLAN.diff)
    })
  })
})
