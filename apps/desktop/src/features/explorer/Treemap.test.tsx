// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from 'vitest'

import { formatBytes } from '@/lib/format'

import {
  act$,
  type Answer,
  button,
  CHILDREN,
  entry,
  failure,
  must,
  renderExplorer,
  ROOT,
} from './explorer-harness'

// happy-dom lays out nothing, so the list shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    scrollToIndex: () => {},
  }),
}))

afterEach(() => {
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

/** Three levels: the root, `web` (node 1) with `src`, and `src` (node 11) with `lib`. */
const LEVELS: Record<number, ReturnType<typeof entry>[]> = {
  0: CHILDREN,
  1: [entry(11, 'src', { size: 8 * 1024 ** 2 }), entry(12, 'docs', { size: 1024 ** 2 })],
  11: [entry(111, 'lib', { size: 8 * 1024 ** 2 })],
}

function render({ at, answers = {} }: { at?: string; answers?: Record<string, Answer> } = {}) {
  return renderExplorer(null, [], {
    at,
    answers: {
      list_children: (body) => LEVELS[Number(body.node)] ?? [],
      node_path: (body) =>
        [
          { node: 0, name: ROOT },
          { node: 1, name: 'web' },
          { node: 11, name: 'src' },
        ].slice(0, { 0: 1, 1: 2, 11: 3 }[Number(body.node)] ?? 1),
      ...answers,
    },
  })
}

/** The accessible names of the treemap tiles. */
function tiles(host: HTMLElement): string[] {
  return [...host.querySelectorAll('svg [tabindex="0"]')].map(
    (found) => found.getAttribute('aria-label') ?? '',
  )
}

/** Whether the treemap has a tile of `name`. */
function hasTile(host: HTMLElement, name: string): boolean {
  return tiles(host).some((label) => label.startsWith(`${name}, `))
}

function click(target: Element) {
  return act$(() => {
    target.dispatchEvent(new MouseEvent('click', { bubbles: true }))
  })
}

function tile(host: HTMLElement, name: string): HTMLElement {
  return must(
    [...host.querySelectorAll<HTMLElement>('svg [tabindex="0"]')].find(
      (t) => t.getAttribute('aria-label')?.startsWith(`${name}, `) === true,
    ),
    `tile ${name}`,
  )
}

function focused(): string | null {
  return document.activeElement?.getAttribute('aria-label') ?? null
}

function press(target: Element, key: string, init: KeyboardEventInit = {}) {
  return act$(() => {
    target.dispatchEvent(
      new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...init }),
    )
  })
}

function depth(host: HTMLElement, levels: string) {
  const group = must(host.querySelector('[aria-label="Treemap depth"]'), 'depth control')
  return act$(() => button(group, levels).click())
}

const WEB = `${ROOT}/web`

/** The current folder of the Explorer. */
function nodeOf(router: Awaited<ReturnType<typeof render>>['router']): number {
  return router.state.location.search.node ?? 0
}

/** Opens `web`, then `src`, with clicks on their tiles. */
async function openWebThenSrc(
  host: HTMLElement,
  router: Awaited<ReturnType<typeof render>>['router'],
) {
  await click(tile(host, 'web'))
  await vi.waitFor(() => expect(nodeOf(router)).toBe(1))
  await vi.waitFor(() => expect(hasTile(host, 'src')).toBe(true))
  await click(tile(host, 'src'))
  await vi.waitFor(() => expect(nodeOf(router)).toBe(11))
}

/** Waits until the path names `name` as the current folder. */
function shows(host: HTMLElement, name: string) {
  return vi.waitFor(() =>
    expect(host.querySelector('[aria-current="page"]')?.textContent).toBe(name),
  )
}

describe('the Explorer treemap', () => {
  it('draws nested levels, two by default, and the depth control changes them', async () => {
    const { host } = await render()

    await vi.waitFor(() => expect(tiles(host)).toContain(`src, ${formatBytes(8 * 1024 ** 2)}`))
    expect(tiles(host)).toContain(`web, ${formatBytes(9 * 1024 ** 2)}`)
    expect(hasTile(host, 'lib')).toBe(false)

    await depth(host, '3 levels')
    await vi.waitFor(() => expect(hasTile(host, 'lib')).toBe(true))

    await depth(host, '1 level')
    expect(hasTile(host, 'src')).toBe(false)
    expect(tiles(host)).toHaveLength(CHILDREN.length)
  })

  it('a failed read keeps the tile of the folder, without a level inside it', async () => {
    const { host } = await render({
      answers: {
        list_children: (body) => {
          const node = Number(body.node)
          if (node === 1) {
            return failure('no access')(body)
          }
          return node === 2 ? [entry(21, 'target', { size: 1024 ** 2 })] : (LEVELS[node] ?? [])
        },
      },
    })
    // The level inside api loads, so the read of web is over too.
    await vi.waitFor(() => expect(hasTile(host, 'target')).toBe(true))

    expect(hasTile(host, 'web')).toBe(true)
    expect(hasTile(host, 'api')).toBe(true)
    expect(hasTile(host, 'src')).toBe(false)
  })

  it('moves focus between tiles with the arrow keys, goes in with Enter and out with Backspace', async () => {
    const { host, router } = await render()
    const web = tile(host, 'web')
    await act$(() => web.focus())
    expect(focused()).toBe(web.getAttribute('aria-label'))

    await press(web, 'ArrowRight')
    const right = focused()
    expect(right).not.toBe(web.getAttribute('aria-label'))
    expect(tiles(host).indexOf(right ?? '')).toBeLessThan(CHILDREN.length)
    await press(must(document.activeElement, 'focus'), 'ArrowLeft')
    expect(focused()).toBe(web.getAttribute('aria-label'))

    await press(web, 'Enter')
    await vi.waitFor(() => expect(nodeOf(router)).toBe(1))
    await vi.waitFor(() => expect(focused()).toMatch(/^src, /u))
    // Backspace goes to the folder above, which the path names.
    await shows(host, 'web')
    await press(must(document.activeElement, 'focus'), 'Backspace')
    await vi.waitFor(() => expect(nodeOf(router)).toBe(0))
    await vi.waitFor(() => expect(focused()).toMatch(/^web, /u))

    // As in Finder, Backspace was a new visit: Back from a tile goes to web, and a tile has the focus.
    await press(must(document.activeElement, 'focus'), 'ArrowLeft', { altKey: true })
    await vi.waitFor(() => expect(nodeOf(router)).toBe(1))
    await vi.waitFor(() => expect(focused()).toMatch(/^src, /u))
  })

  it('gives the focus to a tile once: a click on the path after Enter leaves the treemap alone', async () => {
    const { host, router } = await render()
    await act$(() => tile(host, 'web').focus())
    await press(tile(host, 'web'), 'Enter')
    await vi.waitFor(() => expect(focused()).toMatch(/^src, /u))
    await shows(host, 'web')

    const root = must(host.querySelector<HTMLElement>('nav[aria-label="Path"] a'), 'path link')
    await act$(() => root.click())
    await vi.waitFor(() => expect(nodeOf(router)).toBe(0))
    await vi.waitFor(() => expect(hasTile(host, 'api')).toBe(true))

    expect(host.querySelector('svg')?.contains(document.activeElement)).toBe(false)
  })
})

/** The box of a tile and its hatch, if it has one. */
function shapes(host: HTMLElement, name: string) {
  const [box, hatch] = tile(host, name).querySelectorAll('rect')
  return { box: must(box, `box of ${name}`), hatch }
}

function rectArea(rect: Element): number {
  return Number(rect.getAttribute('width')) * Number(rect.getAttribute('height'))
}

/** Presses `option` in the segmented control `group`. */
function pick(host: HTMLElement, group: string, option: string) {
  return act$(() =>
    button(must(host.querySelector(`[aria-label="${group}"]`), group), option).click(),
  )
}

describe('the treemap modes', () => {
  const MIB = 1024 ** 2
  const DAY = 86_400
  const now = Math.floor(Date.now() / 1000)
  /** `deps`: big, all cleanable JavaScript, one file, written 2 days ago; `logs`: small, half
   * cleanable, 100 files, written 2 years ago. The other entries of the harness follow. */
  const TOP = [
    entry(31, 'deps', {
      size: 8 * MIB,
      cleanable_bytes: 8 * MIB,
      ecosystem: 'js',
      files: 1,
      newest_mtime: now - 2 * DAY,
    }),
    entry(32, 'logs', {
      size: 2 * MIB,
      cleanable_bytes: MIB,
      files: 100,
      newest_mtime: now - 800 * DAY,
    }),
    ...CHILDREN,
  ]

  async function renderTop() {
    const shown = await render({
      answers: {
        list_children: (body) =>
          Number(body.node) === 0 ? TOP : (LEVELS[Number(body.node)] ?? []),
      },
    })
    await vi.waitFor(() => expect(hasTile(shown.host, 'logs')).toBe(true))
    // web shows its level inside it.
    await vi.waitFor(() => expect(hasTile(shown.host, 'src')).toBe(true))
    return shown
  }

  it('draws the ecosystem color and a hatch over the cleanable share of the same tile', async () => {
    const { host } = await renderTop()
    const deps = shapes(host, 'deps')
    const logs = shapes(host, 'logs')

    expect(deps.box.style.fill).toBe('var(--color-eco-js)')
    expect(must(deps.hatch, 'hatch of deps').getAttribute('fill')).toMatch(/^url\(#/u)
    expect(rectArea(must(deps.hatch, 'hatch'))).toBeCloseTo(rectArea(deps.box))
    expect(logs.box.style.fill).toBe('var(--color-mark-other)')
    expect(rectArea(must(logs.hatch, 'hatch of logs'))).toBeCloseTo(rectArea(logs.box) / 2)
    // web has cleanable bytes, but its level inside it carries the hatch.
    expect(shapes(host, 'web').hatch).toBeUndefined()
  })

  it('the mode switch sets the area by file count and the color by age', async () => {
    const { host } = await renderTop()
    const area = (name: string) => rectArea(shapes(host, name).box)
    expect(area('deps')).toBeGreaterThan(area('logs'))

    await pick(host, 'Tile area', 'File count')
    expect(area('logs')).toBeGreaterThan(area('deps'))

    await pick(host, 'Color tiles by', 'Last write')
    expect(shapes(host, 'deps').box.style.fill).toBe('var(--color-age-week)')
    expect(shapes(host, 'logs').box.style.fill).toBe('var(--color-age-older)')
    // api has no known write, so it takes the oldest step too.
    expect(shapes(host, 'api').box.style.fill).toBe('var(--color-age-older)')
    expect(host.textContent).toContain('Last 7 days')
    expect(host.textContent).toContain('Older or unknown')
    // The hatch stays in the age mode.
    expect(shapes(host, 'logs').hatch).toBeDefined()
  })
})

describe('the folder history of the Explorer', () => {
  it('goes back and forward through the folder history with the buttons and Alt+arrows', async () => {
    const { host, router } = await render()
    expect(button(host, 'Back').disabled).toBe(true)
    expect(button(host, 'Forward').disabled).toBe(true)
    await openWebThenSrc(host, router)

    await act$(() => button(host, 'Back').click())
    await vi.waitFor(() => expect(nodeOf(router)).toBe(1))
    await press(document.body, 'ArrowLeft', { altKey: true })
    await vi.waitFor(() => expect(nodeOf(router)).toBe(0))
    expect(button(host, 'Back').disabled).toBe(true)

    await press(document.body, 'ArrowRight', { altKey: true })
    await vi.waitFor(() => expect(nodeOf(router)).toBe(1))
    await act$(() => button(host, 'Forward').click())
    await vi.waitFor(() => expect(nodeOf(router)).toBe(11))
    expect(button(host, 'Forward').disabled).toBe(true)
  })

  it('follows the back and forward of the browser in the folder history', async () => {
    const { host, router } = await render()
    await openWebThenSrc(host, router)

    await act$(() => router.history.back())
    await vi.waitFor(() => expect(nodeOf(router)).toBe(1))

    await vi.waitFor(() => expect(button(host, 'Forward').disabled).toBe(false))
    expect(button(host, 'Back').disabled).toBe(false)
  })

  it('leaves Alt+Left to a text field', async () => {
    const { host, router } = await render()
    await click(tile(host, 'web'))
    await vi.waitFor(() => expect(nodeOf(router)).toBe(1))
    const field = document.createElement('input')
    host.append(field)

    await press(field, 'ArrowLeft', { altKey: true })
    await act$(() => {})
    expect(nodeOf(router)).toBe(1)

    await press(document.body, 'ArrowLeft', { altKey: true })
    await vi.waitFor(() => expect(nodeOf(router)).toBe(0))
  })

  it('starts the history at the folder of a link with a path', async () => {
    const { host, router } = await render({
      at: `/explorer?path=${encodeURIComponent(WEB)}`,
      answers: { entry_at: () => LEVELS[0]?.[0] },
    })

    await vi.waitFor(() => expect(nodeOf(router)).toBe(1))
    await vi.waitFor(() => expect(hasTile(host, 'src')).toBe(true))
    expect(button(host, 'Back').disabled).toBe(true)
  })
})
