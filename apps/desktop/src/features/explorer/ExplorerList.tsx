import type { TreeEntry } from '@dclean/api'
import { cn } from '@dclean/ui/lib/utils'
import { useVirtualizer } from '@tanstack/react-virtual'
import type * as React from 'react'

import { useFillHeight } from '@/components/data-table/fill-height'
import { Boundary } from '@/components/Failure'

import { useExplorerColumns } from './explorer-columns'
import { CELL, COLUMNS, ExplorerRow, ROW_HEIGHT } from './ExplorerRow'
import type { EntryInfo } from './findings'
import { pointAnchor, type MenuAnchor } from './menu-anchor'

interface ExplorerListProps {
  entries: TreeEntry[]
  active: number
  onActive: (index: number) => void
  onOpen: (entry: TreeEntry) => void
  onUp: () => void
  /** The path, the findings, and the section link of an entry. */
  infoOf: (entry: TreeEntry) => EntryInfo
  /** The nodes of the selected rows. */
  selected: ReadonlySet<number>
  onToggle: (entry: TreeEntry) => void
  onMenu: (entry: TreeEntry, anchor: MenuAnchor) => void
  /** An export: no row can be selected. */
  readOnly: boolean
}

type GridKey = 'down' | 'up' | 'open' | 'parent' | 'select' | 'menu'

const KEYS: Partial<Record<string, GridKey>> = {
  ArrowDown: 'down',
  ArrowUp: 'up',
  Enter: 'open',
  Backspace: 'parent',
  ' ': 'select',
  ContextMenu: 'menu',
}

/** What a key does in the grid; Shift F10 opens the menu as the menu key does. */
function gridKey(event: React.KeyboardEvent): GridKey | undefined {
  return event.key === 'F10' && event.shiftKey ? 'menu' : KEYS[event.key]
}

/** Enter opens the current row, Space selects it, and the menu key opens its actions. */
function rowKey(key: GridKey, current: TreeEntry, props: ExplorerListProps) {
  const row = document.getElementById(`explorer-row-${props.active}`)
  if (key === 'open') {
    props.onOpen(current)
  } else if (key === 'select') {
    props.onToggle(current)
  } else if (key === 'menu' && row !== null) {
    props.onMenu(current, row)
  }
}

/** The index of the row of a mouse event. */
function rowAt(event: React.MouseEvent): number {
  const row =
    event.target instanceof Element ? event.target.closest<HTMLElement>('[data-index]') : null
  return Number(row?.dataset.index)
}

/**
 * The children of the current folder as a keyboard grid: Up and Down move, Enter opens, Backspace
 * goes up a level, Space selects, and Shift F10 or the menu key opens the actions. Only the rows in
 * view are in the DOM.
 */
function ExplorerGrid(props: ExplorerListProps) {
  // The virtualizer changes in place, so React Compiler memoization would keep stale rows.
  'use no memo'
  const { entries, active, onActive, onOpen, onUp, infoOf, selected, onToggle, onMenu } = props
  const { hidden, tracks, scrollRef, scrollElement } = useExplorerColumns()
  useFillHeight(scrollElement)
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: entries.length,
    getScrollElement: scrollElement,
    estimateSize: () => ROW_HEIGHT,
    overscan: 12,
  })
  const largest = entries[0]?.size ?? 1
  const total = entries.reduce((sum, entry) => sum + entry.size, 0)

  function move(index: number) {
    const next = Math.max(0, Math.min(entries.length - 1, index))
    onActive(next)
    virtualizer.scrollToIndex(next)
  }

  function onKeyDown(event: React.KeyboardEvent) {
    const key = gridKey(event)
    const current = entries[active]
    if (key === undefined) {
      return
    }
    event.preventDefault()
    if (key === 'down' || key === 'up') {
      move(active + (key === 'down' ? 1 : -1))
    } else if (key === 'parent') {
      onUp()
    } else if (current !== undefined) {
      rowKey(key, current, props)
    }
  }

  // One handler for the clicks and right clicks of every row, so the rows stay plain rows.
  function onPointer(event: React.MouseEvent) {
    const index = rowAt(event)
    const entry = entries[index]
    if (entry === undefined) {
      return
    }
    onActive(index)
    if (event.type === 'contextmenu') {
      event.preventDefault()
      onMenu(entry, pointAnchor(event))
    } else {
      onOpen(entry)
    }
  }

  return (
    <div
      role="grid"
      aria-label="Folders and files, largest first"
      aria-rowcount={entries.length + 1}
      aria-activedescendant={entries.length > 0 ? `explorer-row-${active}` : undefined}
      tabIndex={0}
      onKeyDown={onKeyDown}
      onClick={onPointer}
      onContextMenu={onPointer}
      className="rounded-t-xl focus-visible:outline-offset-[-2px]"
      style={{ ['--tracks' as string]: tracks }}
    >
      <ExplorerHeader hidden={hidden} />
      <div ref={scrollRef} role="presentation" className="overflow-x-hidden overflow-y-auto">
        <div
          role="presentation"
          className="relative"
          style={{ height: virtualizer.getTotalSize() }}
        >
          {virtualizer.getVirtualItems().map((row) => {
            const entry = entries[row.index]
            if (entry === undefined) {
              return null
            }
            return (
              <ExplorerRow
                key={entry.node}
                entry={entry}
                index={row.index}
                start={row.start}
                active={row.index === active}
                largest={largest}
                total={total}
                info={infoOf(entry)}
                checked={selected.has(entry.node)}
                readOnly={props.readOnly}
                onToggle={() => onToggle(entry)}
                hidden={hidden}
                onMenu={(anchor) => {
                  onActive(row.index)
                  onMenu(entry, anchor)
                }}
              />
            )
          })}
        </div>
      </div>
    </div>
  )
}

/** The column headers of the Explorer grid, without the columns that the width hides. */
function ExplorerHeader({ hidden }: { hidden: Partial<Record<string, boolean>> }) {
  return (
    <div
      role="row"
      aria-rowindex={1}
      className={cn(COLUMNS, 'border-b py-2 text-xs font-medium text-muted-foreground')}
    >
      <span role="columnheader" className="ps-4">
        <span className="sr-only">Select</span>
      </span>
      <span role="columnheader" className="pe-3">
        Name
      </span>
      <span role="columnheader" className={cn(CELL, 'text-right')}>
        Size
      </span>
      {hidden.share !== false && (
        <span role="columnheader" className={CELL}>
          Share
        </span>
      )}
      <span role="columnheader" className={cn(CELL, 'text-right')}>
        Cleanable
      </span>
      {hidden.findings !== false && (
        <span role="columnheader" className={CELL}>
          Findings
        </span>
      )}
      <span role="columnheader">
        <span className="sr-only">Actions</span>
      </span>
    </div>
  )
}

/** ExplorerGrid in a boundary, so a failure stays in this panel. */
export function ExplorerList(props: Parameters<typeof ExplorerGrid>[0]) {
  return (
    <Boundary>
      <ExplorerGrid {...props} />
    </Boundary>
  )
}
