// @vitest-environment happy-dom
// @vitest-environment-options { "settings": { "enableJavaScriptEvaluation": true, "suppressInsecureJavaScriptEnvironmentWarning": true } }
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'

import indexHtml from '../../../index.html?raw'
import themeScript from '../../../public/theme.js?raw'
import { ThemeSwitch } from './ThemeSwitch'

// React reads this flag to support act() outside a test renderer.
Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

const html = document.documentElement
let root: Root | null = null

/** The `prefers-color-scheme: dark` query of a system whose theme the test sets. */
class SystemTheme extends EventTarget implements MediaQueryList {
  readonly media = '(prefers-color-scheme: dark)'
  matches = false
  onchange = null

  // The deprecated listener methods, which public/theme.js does not use.
  addListener() {
    throw new Error('use addEventListener')
  }
  removeListener() {
    throw new Error('use removeEventListener')
  }

  set(dark: boolean) {
    this.matches = dark
    this.dispatchEvent(new Event('change'))
  }
}

let system = new SystemTheme()

/** A load of the page: index.html runs public/theme.js before anything else. */
function load() {
  html.className = ''
  const script = document.createElement('script')
  script.textContent = themeScript
  document.head.append(script)
}

function theme(): string {
  return html.className
}

function renderSwitch() {
  const container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
  act(() => root?.render(<ThemeSwitch />))
}

function button(label: string): HTMLElement {
  const found = document.querySelector<HTMLElement>(`button[aria-label="${label}"]`)
  if (found === null) {
    throw new Error(`no button ${label}`)
  }
  return found
}

function click(label: string) {
  act(() => button(label).click())
}

beforeEach(() => {
  localStorage.clear()
  system = new SystemTheme()
  vi.spyOn(window, 'matchMedia').mockReturnValue(system)
})

afterEach(() => {
  act(() => root?.unmount())
  root = null
  document.body.innerHTML = ''
  vi.restoreAllMocks()
})

it('loads the theme script in <head> as a blocking script, before the first paint', () => {
  const head = /<head>([\s\S]*)<\/head>/u.exec(indexHtml)?.[1] ?? ''
  expect(head).toContain('<script src="/theme.js"></script>')
  expect(indexHtml).not.toMatch(/<html[^>]*class=/u)
})

it('follows the system theme by default', () => {
  system.set(true)
  load()
  expect(theme()).toBe('dark')

  system.set(false)
  expect(theme()).toBe('light')
})

it('picks System, Light, or Dark with the switch, and keeps the choice after a reload', () => {
  system.set(true)
  load()
  renderSwitch()
  expect(button('System theme').getAttribute('aria-pressed')).toBe('true')

  click('Light theme')
  expect(theme()).toBe('light')
  system.set(false)
  system.set(true)
  expect(theme()).toBe('light')

  act(() => root?.unmount())
  load()
  expect(theme()).toBe('light')
  renderSwitch()
  expect(button('Light theme').getAttribute('aria-pressed')).toBe('true')

  click('Dark theme')
  system.set(false)
  expect(theme()).toBe('dark')

  click('System theme')
  expect(theme()).toBe('light')
  load()
  expect(theme()).toBe('light')
})

it('reads a blocked storage as the system theme, and still applies a choice it cannot save', () => {
  vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
    throw new DOMException('blocked', 'SecurityError')
  })
  vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
    throw new DOMException('blocked', 'SecurityError')
  })
  system.set(true)
  load()
  expect(theme()).toBe('dark')
  renderSwitch()
  expect(button('System theme').getAttribute('aria-pressed')).toBe('true')

  click('Light theme')
  expect(theme()).toBe('light')
  expect(button('Light theme').getAttribute('aria-pressed')).toBe('true')
})

it('reads an unknown saved value as the system theme', () => {
  localStorage.setItem('dclean.theme', 'blue')
  system.set(true)
  load()
  expect(theme()).toBe('dark')
  renderSwitch()
  expect(button('System theme').getAttribute('aria-pressed')).toBe('true')
})
