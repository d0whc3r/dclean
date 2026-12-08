// @vitest-environment happy-dom
import type { McpCall, McpStats, McpStatus } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { Mcp } from './Mcp'

const MIB = 1024 * 1024

const CALLS: McpCall[] = [
  {
    id: 2,
    at: '2026-12-07T10:05:00Z',
    tool: 'trash',
    args: '/src/web/node_modules',
    ok: false,
    error: 'moving to the Trash is off',
    trashed_bytes: 0,
  },
  {
    id: 1,
    at: '2026-12-07T10:00:00Z',
    tool: 'list_rules',
    args: '',
    ok: true,
    error: null,
    trashed_bytes: 0,
  },
]

const STATS: McpStats = {
  calls: 3,
  errors: 1,
  trashed_bytes: 300 * MIB,
  last_call: CALLS[0] ?? null,
  tools: [
    {
      tool: 'trash',
      calls: 2,
      errors: 1,
      trashed_bytes: 300 * MIB,
      last_at: '2026-12-07T10:05:00Z',
    },
    { tool: 'list_rules', calls: 1, errors: 0, trashed_bytes: 0, last_at: '2026-12-07T10:00:00Z' },
  ],
  by_day: [{ day: '2026-12-07', calls: 3, errors: 1, trashed_bytes: 300 * MIB }],
}

const status = vi.hoisted(() => ({
  value: {
    config: { enabled: false, allow_trash: false, gui_link: true },
    register_command: 'claude mcp add dclean -- dclean mcp',
    link_live: false,
  } as McpStatus,
}))
const api = vi.hoisted(() => ({
  mcpStatus: vi.fn(() => Promise.resolve(status.value)),
  mcpStats: vi.fn(() => Promise.resolve(STATS)),
  mcpCalls: vi.fn(() => Promise.resolve(CALLS)),
  setMcpConfig: vi.fn(() => Promise.resolve(null)),
}))
vi.mock('@dclean/api', () => ({ api }))
const toast = vi.hoisted(() => vi.fn())
vi.mock('sonner', () => ({ toast }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

async function render() {
  const host = document.createElement('div')
  document.body.append(host)
  act(() => {
    createRoot(host).render(
      <QueryClientProvider client={new QueryClient()}>
        <Mcp />
      </QueryClientProvider>,
    )
  })
  // The three reads resolve after the first render.
  await act(async () => {
    await new Promise((resolve) => {
      setTimeout(resolve, 20)
    })
  })
}

function toggle(name: string): HTMLElement {
  const found = document.querySelector<HTMLElement>(`[role="switch"][aria-label="${name}"]`)
  if (found === null) {
    throw new Error(`no switch ${name}`)
  }
  return found
}

function button(name: string, root: ParentNode = document): HTMLButtonElement {
  const found = [...root.querySelectorAll('button')].find((b) => b.textContent.trim() === name)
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

describe('Mcp', () => {
  it('shows the stats, the calls by tool and day, the recent calls, and the setup help', async () => {
    const writeText = vi.fn(() => Promise.resolve())
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    await render()

    const text = document.body.textContent
    expect(text).toContain('3 calls by AI clients, 1 failed. 300.0 MiB moved to the Trash')
    expect(text).toMatch(/The last call was trash on .+, and it failed\./u)
    expect(text).toContain('The most calls, 3, were on 2026-12-07.')
    expect(document.querySelector('table caption')?.textContent).toContain('MCP calls by')
    expect(text).toContain('list_rules')
    // The rows of the virtual table need a layout, so the e2e test checks them.
    expect(document.querySelector('[role="table"][aria-label="Recent MCP calls"]')).not.toBeNull()
    expect(text).toContain('claude mcp add dclean -- dclean mcp')
    expect(text).toContain('The GUI link is off.')

    click(button('Copy'))
    await vi.waitFor(() => {
      expect(writeText).toHaveBeenCalledWith('claude mcp add dclean -- dclean mcp')
    })
  })

  it('writes the MCP server switch', async () => {
    await render()

    click(toggle('MCP server'))

    await vi.waitFor(() => {
      expect(api.setMcpConfig).toHaveBeenCalledWith({
        enabled: true,
        allow_trash: false,
        gui_link: true,
      })
    })
  })

  it('asks before Trash moves turn on, and Cancel leaves them off', async () => {
    await render()

    click(toggle('Moves to the Trash'))
    const dialog = document.querySelector('[role="alertdialog"]')
    expect(dialog?.textContent).toContain('Let AI clients move files to the Trash?')
    click(button('Cancel', dialog ?? document))

    await vi.waitFor(() => {
      expect(document.querySelector('[role="alertdialog"]')).toBeNull()
    })
    expect(api.setMcpConfig).not.toHaveBeenCalled()
    expect(toggle('Moves to the Trash').getAttribute('aria-checked')).toBe('false')

    click(toggle('Moves to the Trash'))
    click(
      button(
        'Allow moves to the Trash',
        document.querySelector('[role="alertdialog"]') ?? document,
      ),
    )
    await vi.waitFor(() => {
      expect(api.setMcpConfig).toHaveBeenCalledWith({
        enabled: false,
        allow_trash: true,
        gui_link: true,
      })
    })
  })
})
