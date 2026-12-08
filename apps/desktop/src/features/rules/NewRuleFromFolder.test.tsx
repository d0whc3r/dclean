// @vitest-environment happy-dom
import type { Rule, RuleTest } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { NewRuleFromFolder } from './NewRuleFromFolder'

const HOME_PATH = '/home/me/.cache/mytool'

const DRAFT: Rule = {
  id: 'mytool',
  name: 'mytool',
  safety: 'caution',
  paths: [HOME_PATH, '~/.cache/other'],
  clean_cmd: null,
  restore: 'TODO: say how mytool makes this folder again.',
}

const ZERO: RuleTest = {
  scanned: true,
  count: 0,
  bytes: 0,
  paths: [],
  notes: [`${HOME_PATH} does not exist`],
  home_paths: [{ path: HOME_PATH, portable: '~/.cache/mytool' }],
}

const api = vi.hoisted(() => ({
  ruleDraftFrom: vi.fn<(path: string) => Promise<Rule>>(),
  testRule: vi.fn<() => Promise<RuleTest>>(),
  saveRule: vi.fn(() => Promise.resolve(null)),
}))
vi.mock('@dclean/api', () => ({ api }))
const toast = vi.hoisted(() => vi.fn())
vi.mock('sonner', () => ({ toast }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function render() {
  const host = document.createElement('div')
  document.body.append(host)
  act(() => {
    createRoot(host).render(
      <QueryClientProvider client={new QueryClient()}>
        <NewRuleFromFolder path="/home/me/.cache/mytool" />
      </QueryClientProvider>,
    )
  })
}

function click(name: string) {
  const found = [...document.querySelectorAll('button')].find((b) => b.textContent === name)
  if (found === undefined) {
    throw new Error(`no button ${name}: ${document.body.textContent}`)
  }
  act(() => {
    found.click()
  })
}

function cachePaths(): string {
  const label = [...document.querySelectorAll('label')].find((l) => l.textContent === 'Cache paths')
  const field = document.getElementById(label?.htmlFor ?? '')
  return field instanceof HTMLTextAreaElement ? field.value : ''
}

afterEach(() => {
  document.body.innerHTML = ''
  vi.clearAllMocks()
})

describe('NewRuleFromFolder', () => {
  it('opens the editor with the draft of the folder, and Cancel saves nothing', async () => {
    api.ruleDraftFrom.mockResolvedValue(DRAFT)
    api.testRule.mockResolvedValue(ZERO)
    render()
    click('New rule from this folder')
    await vi.waitFor(() => {
      expect(cachePaths()).toBe(`${HOME_PATH}\n~/.cache/other`)
    })
    expect(api.ruleDraftFrom).toHaveBeenCalledWith('/home/me/.cache/mytool', expect.anything())
    expect(document.body.textContent).toContain('New rule')
    click('Cancel')
    expect(cachePaths()).toBe('')
    expect(api.saveRule).not.toHaveBeenCalled()
  })

  it('shows the refusal of the draft in a toast and opens no editor', async () => {
    api.ruleDraftFrom.mockRejectedValue(new Error('/home/me/link is a symlink'))
    render()
    click('New rule from this folder')
    await vi.waitFor(() => {
      expect(toast).toHaveBeenCalledWith(expect.stringContaining('/home/me/link is a symlink'))
    })
    expect(document.body.textContent).not.toContain('Save rule')
  })

  it('explains a zero match, and Use ~/ replaces the home path only on a click', async () => {
    api.ruleDraftFrom.mockResolvedValue(DRAFT)
    api.testRule.mockResolvedValue(ZERO)
    render()
    click('New rule from this folder')
    await vi.waitFor(() => {
      expect(document.body.textContent).toContain(`${HOME_PATH} does not exist`)
    })
    expect(document.body.textContent).toContain('~/.cache/mytool to share the rule')
    expect(cachePaths()).toBe(`${HOME_PATH}\n~/.cache/other`)
    click('Use ~/')
    expect(cachePaths()).toBe('~/.cache/mytool\n~/.cache/other')
    expect(api.saveRule).not.toHaveBeenCalled()
  })
})
