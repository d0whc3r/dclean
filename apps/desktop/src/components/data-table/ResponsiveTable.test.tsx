// @vitest-environment happy-dom
import { Checkbox } from '@dclean/ui/components/checkbox'
import { act } from 'react'
import { createRoot, type Root } from 'react-dom/client'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { ShortPath } from '@/components/data'
import { WidthStepContext, type WidthStep } from '@/lib/width-step'

import { ColumnsMenu } from './ColumnsMenu'
import { DataTable } from './DataTable'
import type { DataColumn } from './features'
import { useDataTable } from './useDataTable'

// happy-dom lays out nothing, so the table shows every row.
vi.mock('@tanstack/react-virtual', () => ({
  useVirtualizer: ({ count }: { count: number }) => ({
    getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: 0 })),
    getTotalSize: () => 0,
    measureElement: () => {},
  }),
}))

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

interface Item {
  path: string
  size: number
  rule: string
}

const ITEMS: Item[] = [
  { path: '/home/ana/projects/web/node_modules', size: 300, rule: 'Node.js' },
  { path: '/home/ana/projects/api/target', size: 200, rule: 'Cargo' },
]

const COLUMNS: DataColumn<Item>[] = [
  {
    id: 'select',
    meta: { label: 'Select' },
    size: 40,
    enableHiding: false,
    cell: ({ row }) => (
      <Checkbox
        aria-label={`Select ${row.original.path}`}
        // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
        checked={row.getIsSelected()}
        onCheckedChange={(on) => row.toggleSelected(on)}
      />
    ),
  },
  {
    id: 'size',
    header: 'Size',
    meta: { label: 'Size' },
    size: 96,
    accessorFn: (item) => item.size,
    sortFn: 'basic',
  },
  {
    id: 'rule',
    header: 'Rule',
    meta: { label: 'Rule', priority: 1 },
    size: 160,
    accessorFn: (item) => item.rule,
    sortFn: 'text',
  },
  {
    id: 'path',
    header: 'Path',
    meta: { label: 'Path', grow: true },
    size: 160,
    accessorFn: (item) => item.path,
    sortFn: 'text',
    cell: ({ row }) => <ShortPath path={row.original.path} />,
  },
  {
    id: 'note',
    header: 'Note',
    meta: { label: 'Note', priority: 2 },
    size: 80,
    enableSorting: false,
    cell: () => 'cache',
  },
]

function Items() {
  'use no memo'
  const model = useDataTable({
    id: 'responsive-test',
    rows: ITEMS,
    columns: COLUMNS,
    getRowId: (item) => item.path,
    initialSort: [{ id: 'size', desc: true }],
    options: { enableRowSelection: true },
  })
  return (
    <>
      <ColumnsMenu model={model} />
      <DataTable label="Items" model={model} rowHeight={40} />
    </>
  )
}

let container: HTMLDivElement
let root: Root

function render(step: WidthStep) {
  container = document.createElement('div')
  document.body.append(container)
  root = createRoot(container)
  act(() => {
    root.render(
      <WidthStepContext value={step}>
        <Items />
      </WidthStepContext>,
    )
  })
}

function table() {
  const found = container.querySelector<HTMLElement>('[role="table"]')
  if (found === null) {
    throw new Error('no table')
  }
  return found
}

function rows() {
  return [
    ...table().querySelectorAll<HTMLElement>(
      '[role="rowgroup"] + [role="rowgroup"] > [role="row"]',
    ),
  ]
}

function headers() {
  return [...table().querySelectorAll('[role="columnheader"]')].map((cell) => cell.textContent)
}

/**
 * Presses a key on `target` as a browser does. happy-dom has no default actions, so this adds the
 * click that a browser sends to a native button: on keydown for Enter, on keyup for Space.
 */
function press(target: HTMLElement, key: 'Enter' | ' ') {
  const send = (type: string) =>
    target.dispatchEvent(new KeyboardEvent(type, { key, bubbles: true, cancelable: true }))
  act(() => {
    target.focus()
    const down = send('keydown')
    const up = send('keyup')
    const activate = key === 'Enter' ? down : up
    if (activate && target instanceof HTMLButtonElement) {
      target.click()
    }
  })
}

function button(name: string, scope: ParentNode = document) {
  const found = [...scope.querySelectorAll<HTMLElement>('button')].find(
    (b) => b.getAttribute('aria-label') === name || b.textContent === name,
  )
  if (found === undefined) {
    throw new Error(`no button ${name}`)
  }
  return found
}

beforeEach(() => {
  localStorage.clear()
  // A container wide enough for every column, so only the width step hides one.
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(1000)
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
  vi.restoreAllMocks()
})

describe('a DataTable at the narrow step', () => {
  it('shows one card per row, with the hidden columns on a second line under their names', () => {
    render('narrow')
    expect(table().dataset.layout).toBe('cards')
    expect(headers()).toEqual(['', 'Size', 'Path', 'Rule', 'Note'])
    expect(rows().map((row) => row.textContent)).toEqual([
      expect.stringContaining('RuleNode.js'),
      expect.stringContaining('RuleCargo'),
    ])
  })

  it('keeps the selection: Space on the check box of a card toggles its row', () => {
    render('narrow')
    const select = table().querySelector<HTMLElement>(
      '[role="checkbox"][aria-label="Select /home/ana/projects/api/target"]',
    )
    if (select === null) {
      throw new Error('no check box')
    }
    press(select, ' ')
    expect(rows().map((row) => row.dataset.selected)).toEqual(['false', 'true'])
    press(select, ' ')
    expect(rows().map((row) => row.dataset.selected)).toEqual(['false', 'false'])
  })

  it('keeps the sort from the keyboard, also by a hidden column', () => {
    render('narrow')
    press(button('Rule', table()), 'Enter')
    expect(rows()[0]?.textContent).toContain('Cargo')
    press(button('Size', table()), 'Enter')
    expect(rows()[0]?.textContent).toContain('web')
  })

  it('gives each hidden column one header, in the order of its cells, with aria-sort', () => {
    render('narrow')
    const folded = [
      ...table().querySelectorAll<HTMLElement>('[role="presentation"] > [role="columnheader"]'),
    ]
    const cells = rows()[0]?.querySelectorAll('.col-span-full > [role="cell"]') ?? []
    expect(folded.map((header) => header.textContent)).toEqual(['Rule', 'Note'])
    expect(folded).toHaveLength(cells.length)
    expect(folded[1]?.querySelector('button')).toBeNull()
    press(button('Rule', table()), 'Enter')
    expect(folded[0]?.getAttribute('aria-sort')).toBe('ascending')
  })
})

describe('a DataTable at the wide step', () => {
  it('shows every column as a row, and no second line', () => {
    render('wide')
    expect(table().dataset.layout).toBe('rows')
    expect(headers()).toEqual(['', 'Size', 'Rule', 'Path', 'Note'])
    expect(rows()[0]?.textContent).not.toContain('RuleNode.js')
  })
})

describe('a path in a cell', () => {
  it('shortens in the middle, and gives the whole path in its tooltip', () => {
    render('wide')
    const path = table().querySelector<HTMLElement>('[title="/home/ana/projects/web/node_modules"]')
    expect([...(path?.children ?? [])].map((part) => part.textContent)).toEqual([
      '/home/ana/projects/',
      'web/node_modules',
    ])
  })
})

describe('the Columns menu', () => {
  it('hides a column, and the table keeps the choice after a reload', () => {
    render('wide')
    act(() => button('Columns').click())
    const label = [...document.querySelectorAll('label')].find((l) =>
      l.textContent?.endsWith('Path'),
    )
    act(() => label?.click())
    expect(headers()).not.toContain('Path')

    act(() => root.unmount())
    container.remove()
    render('wide')
    expect(headers()).toEqual(['', 'Size', 'Rule', 'Note'])
  })
})
