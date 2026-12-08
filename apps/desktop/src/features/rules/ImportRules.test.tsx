// @vitest-environment happy-dom
import type { RuleImportCheck } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { ImportRules } from './ImportRules'

const ZIG = '[[rule]]\nid = "myzig"\n'

const NEW: RuleImportCheck = {
  id: 'myzig',
  name: 'Zig output',
  status: 'new',
  replaces: null,
  reason: null,
}
const REPLACES: RuleImportCheck = {
  id: 'cargo',
  name: 'Cargo',
  status: 'replaces',
  replaces: 'builtin',
  reason: null,
}
const INVALID: RuleImportCheck = {
  id: 'myhome',
  name: 'Home',
  status: 'invalid',
  replaces: null,
  reason: 'rule "myhome": "~" is the home folder',
}

const api = vi.hoisted(() => ({
  previewRuleImport: vi.fn<(text: string) => Promise<RuleImportCheck[]>>(),
  importRules: vi.fn((_text: string, _onlyValid: boolean) => Promise.resolve(['myzig'])),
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
        <ImportRules />
      </QueryClientProvider>,
    )
  })
  click('Import TOML')
}

function button(name: string) {
  return [...document.querySelectorAll('button')].find((b) => b.textContent === name)
}

function click(name: string) {
  const found = button(name)
  if (found === undefined) {
    throw new Error(`no button ${name}: ${document.body.textContent}`)
  }
  act(() => {
    found.click()
  })
}

function pick(files: File[]) {
  const input = document.querySelector<HTMLInputElement>('input[type=file]')
  if (input === null) {
    throw new Error('no file picker')
  }
  Object.defineProperty(input, 'files', { configurable: true, value: files })
  act(() => {
    input.dispatchEvent(new Event('change', { bubbles: true }))
  })
}

function paste(text: string) {
  const area = document.querySelector('textarea')
  if (area === null) {
    throw new Error('no text field')
  }
  // oxlint-disable-next-line typescript/unbound-method -- the prototype setter makes React see the change
  const setValue = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set
  act(() => {
    setValue?.call(area, text)
    area.dispatchEvent(new Event('input', { bubbles: true }))
  })
}

afterEach(() => {
  document.body.innerHTML = ''
  vi.clearAllMocks()
})

describe('ImportRules', () => {
  it('has a file picker for .toml files next to the paste field', () => {
    render()
    const input = document.querySelector<HTMLInputElement>('input[type=file]')
    expect(input?.accept).toBe('.toml')
    expect(input?.multiple).toBe(true)
    expect(document.querySelector('textarea')).not.toBeNull()
  })

  it('checks the picked files, shows each rule, and imports only after the confirm', async () => {
    api.previewRuleImport.mockResolvedValue([NEW, REPLACES])
    render()
    pick([new File([ZIG], 'zig.toml'), new File(['[[rule]]\nid = "cargo"'], 'cargo.toml')])
    await vi.waitFor(() => {
      expect(document.body.textContent).toContain('Replaces the built-in rule')
    })
    const text = api.previewRuleImport.mock.calls[0]?.[0] ?? ''
    expect(text).toContain(`# zig.toml\n${ZIG}`)
    expect(text).toContain('# cargo.toml\n[[rule]]\nid = "cargo"\n')
    expect(document.querySelector('textarea')?.value).toBe(text)
    expect(document.body.textContent).toContain('New myzig Zig output')

    click('Import')
    expect(document.body.textContent).toContain(
      'Save 2 rules to rules.d, which replaces 1 existing rule?',
    )
    expect(api.importRules).not.toHaveBeenCalled()
    click('Confirm import')
    await vi.waitFor(() => {
      expect(api.importRules).toHaveBeenCalledWith(text, false)
    })
  })

  it('keeps Import off with an invalid rule until only the valid rules are chosen', async () => {
    api.previewRuleImport.mockResolvedValue([NEW, INVALID])
    render()
    paste(ZIG)
    click('Check')
    await vi.waitFor(() => {
      expect(document.body.textContent).toContain('is the home folder')
    })
    expect(api.previewRuleImport).toHaveBeenCalledWith(ZIG)
    expect(button('Import')?.disabled).toBe(true)

    const onlyValid = [...document.querySelectorAll('label')].find((l) =>
      l.textContent?.includes('Import only the valid rules'),
    )
    act(() => {
      onlyValid?.click()
    })
    expect(button('Import')?.disabled).toBe(false)
    click('Import')
    expect(document.body.textContent).toContain('and skip 1 invalid rule?')
    click('Confirm import')
    await vi.waitFor(() => {
      expect(api.importRules).toHaveBeenCalledWith(ZIG, true)
    })
  })

  it('shows the error of a text that is not a rule file and offers no import', async () => {
    api.previewRuleImport.mockRejectedValue(new Error('[[rule]] 1: unknown field "restored"'))
    render()
    paste(ZIG)
    click('Check')
    await vi.waitFor(() => {
      expect(document.body.textContent).toContain('unknown field "restored"')
    })
    expect(button('Import')).toBeUndefined()
    expect(api.importRules).not.toHaveBeenCalled()
  })
})

describe('ImportRules errors', () => {
  it('shows each rule when the ids repeat', async () => {
    const twice = {
      ...INVALID,
      id: 'myzig',
      reason: 'rule "myzig": the import holds this id more than once',
    }
    api.previewRuleImport.mockResolvedValue([NEW, twice, twice])
    const error = vi.spyOn(console, 'error')
    render()
    paste(ZIG)
    click('Check')
    await vi.waitFor(() => {
      expect(document.querySelectorAll('[aria-label="Import preview"] li')).toHaveLength(3)
    })
    expect(error.mock.calls.flat().join(' ')).not.toContain('same key')
    error.mockRestore()
  })

  it('refuses a picked file over 1 MiB and names it', async () => {
    render()
    pick([new File(['x'.repeat(1024 * 1024 + 1)], 'big.toml')])
    await vi.waitFor(() => {
      expect(document.body.textContent).toContain('big.toml has 1048577 bytes')
    })
    expect(api.previewRuleImport).not.toHaveBeenCalled()
  })

  it('shows the error of the import alone', async () => {
    api.previewRuleImport.mockResolvedValue([NEW])
    api.importRules.mockRejectedValueOnce(new Error('nothing imported: disk full'))
    render()
    paste(ZIG)
    click('Check')
    await vi.waitFor(() => {
      expect(button('Import')?.disabled).toBe(false)
    })
    click('Import')
    click('Confirm import')
    await vi.waitFor(() => {
      expect(document.querySelector('[role=alert]')?.textContent).toBe(
        'nothing imported: disk full',
      )
    })
  })

  it('asks for a new check after an edit of the text', async () => {
    api.previewRuleImport.mockResolvedValue([NEW])
    render()
    paste(ZIG)
    click('Check')
    await vi.waitFor(() => {
      expect(button('Import')?.disabled).toBe(false)
    })
    paste(`${ZIG}# changed\n`)
    expect(button('Import')).toBeUndefined()
    expect(button('Check')?.disabled).toBe(false)
  })
})
