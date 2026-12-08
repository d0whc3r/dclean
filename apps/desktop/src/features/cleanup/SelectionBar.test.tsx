// @vitest-environment happy-dom
import type { Candidate } from '@dclean/api'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { describe, expect, it, vi } from 'vitest'

import { SelectionBar } from './SelectionBar'

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

function candidate(path: string, extra: Partial<Candidate> = {}): Candidate {
  return {
    path,
    size: 1024 ** 2,
    rule_id: 'node',
    rule_name: 'Node.js',
    ecosystem: 'js',
    safety: 'safe',
    marker: 'package.json',
    clean_cmd: null,
    docs_url: null,
    restore: 'npm install',
    project: path.replace(/\/[^/]+$/u, ''),
    ...extra,
  }
}

describe('SelectionBar', () => {
  it('shows safety warning for caution/dangerous items and bulk actions for mixed commands', () => {
    const items = [
      candidate('/p/api/target', {
        rule_id: 'cargo',
        rule_name: 'Cargo',
        ecosystem: 'rust',
        clean_cmd: 'cargo clean',
        docs_url: null,
        safety: 'safe',
      }),
      candidate('/p/web/.next', {
        rule_id: 'nextjs',
        rule_name: 'Next.js',
        safety: 'caution',
      }),
    ]
    const noop = vi.fn<() => void>()
    const onRunCommands = vi.fn<() => void>()
    const onPreferCommands = vi.fn<() => void>()
    const onIgnore = vi.fn<() => void>()
    const onProtect = vi.fn<(projects: string[]) => void>()

    const host = document.createElement('div')
    document.body.append(host)
    const root = createRoot(host)
    act(() => {
      root.render(
        <SelectionBar
          items={items}
          busy={false}
          onClear={noop}
          onDelete={noop}
          onTrash={noop}
          onRunCommands={onRunCommands}
          onPreferCommands={onPreferCommands}
          onIgnore={onIgnore}
          onProtect={onProtect}
        />,
      )
    })

    expect(host.textContent).toContain('2 selected')
    expect(host.querySelector('[aria-label="Safety warning"]')).not.toBeNull()
    expect(host.textContent).toContain('1 Caution')
    expect(host.textContent).toContain('Run commands (1)')
    expect(host.textContent).toContain('Prefer commands')
    expect(host.textContent).toContain('Protect 2 projects')

    const buttons = [...host.querySelectorAll('button')]
    const click = (label: string) => {
      const btn = buttons.find((el) => el.textContent?.includes(label))
      expect(btn).toBeDefined()
      act(() => {
        btn?.click()
      })
    }

    click('Run commands (1)')
    expect(onRunCommands).toHaveBeenCalledOnce()

    click('Prefer commands')
    expect(onPreferCommands).toHaveBeenCalledOnce()

    click('Ignore')
    expect(onIgnore).toHaveBeenCalledOnce()

    click('Protect 2 projects')
    expect(onProtect).toHaveBeenCalledWith(['/p/api', '/p/web'])

    act(() => root.unmount())
    host.remove()
  })

  it('omits safety warning when only safe items are selected', () => {
    const items = [candidate('/p/web/node_modules', { safety: 'safe' })]
    const noop = vi.fn<() => void>()
    const noopProtect = vi.fn<(projects: string[]) => void>()
    const host = document.createElement('div')
    document.body.append(host)
    const root = createRoot(host)
    act(() => {
      root.render(
        <SelectionBar
          items={items}
          busy={false}
          onClear={noop}
          onDelete={noop}
          onTrash={noop}
          onRunCommands={noop}
          onPreferCommands={noop}
          onIgnore={noop}
          onProtect={noopProtect}
        />,
      )
    })

    expect(host.querySelector('[aria-label="Safety warning"]')).toBeNull()
    expect(host.textContent).toContain('Protect project')
    expect(host.textContent).not.toContain('Run clean commands')

    act(() => root.unmount())
    host.remove()
  })
})
