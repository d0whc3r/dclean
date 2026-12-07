// @vitest-environment happy-dom
import type { InstalledApp, PlanItem } from '@dclean/api'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act } from 'react'
import { createRoot } from 'react-dom/client'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { PlanTable } from './PlanTable'

vi.mock('@dclean/api', () => ({ api: { startJobs: vi.fn() } }))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const ITEM: PlanItem = {
  path: '/Applications/A.app',
  size: 1024,
  confidence: 'high',
  needs_root: false,
  dev: 1,
  ino: 1,
}

function app(scope: InstalledApp['scope']): InstalledApp {
  return {
    id: 'com.example.a',
    name: 'A',
    version: null,
    path: '/Applications/A.app',
    source: 'bundle',
    package: null,
    scope,
  }
}

let container: HTMLDivElement

function render(scope: InstalledApp['scope'], running: boolean) {
  container = document.createElement('div')
  document.body.append(container)
  act(() => {
    createRoot(container).render(
      <QueryClientProvider client={new QueryClient()}>
        <PlanTable app={app(scope)} items={[ITEM]} command={null} running={running} />
      </QueryClientProvider>,
    )
  })
}

function uninstall() {
  return [...container.querySelectorAll('button')].find((b) => b.textContent === 'Uninstall')
}

afterEach(() => container.remove())

describe('PlanTable', () => {
  it('protects a system app: a note and a disabled Uninstall', () => {
    render('system', false)
    expect(container.textContent).toContain('A is protected')
    expect(uninstall()?.disabled).toBe(true)
  })

  it('warns when the app is running and keeps Uninstall', () => {
    render('user', true)
    expect(container.textContent).toContain('A is running')
    expect(uninstall()?.disabled).toBe(false)
  })
})
