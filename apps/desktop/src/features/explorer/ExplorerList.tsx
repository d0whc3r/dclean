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
  /** The names of the entries that left the folder and keep their place. */
  gone: ReadonlySet<string>
  active: number
  onActive: (index: number) => void
  onOpen: (entry: TreeEntry) => void
  /** The path, the findings, and the section link of an entry. */
  infoOf: (entry: TreeEntry) => EntryInfo
  /** The nodes of the selected rows. */
  selected: ReadonlySet<number>
  onToggle: (entry: TreeEntry) => void
  onMenu: (entry: TreeEntry, anchor: MenuAnchor) => void
  /** An export: no row can be selected. */
  readOnly: boolean
}

/** The index of the row of a mouse event. */
function rowAt(event: React.MouseEvent): number {
  const row =
    event.target instanceof Element ? event.target.closest<HTMLElement>('[data-index]') : null
  return Number(row?.dataset.index)
}

/**
 * The children of the current folder: a click opens a row, and a right click or the row button
 * opens its actions. Only the rows in view are in the DOM.
 */
function ExplorerGrid(props: ExplorerListProps) {
  // The virtualizer changes in place, so React Compiler memoization would keep stale rows.
  'use no memo'
  const { entries, gone, active, onActive, onOpen, infoOf, selected, onToggle, onMenu } = props
  const { hidden, tracks, scrollRef, scrollElement } = useExplorerColumns()
  useFillHeight(scrollElement)
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: entries.length,
    getScrollElement: scrollElement,
    estimateSize: () => ROW_HEIGHT,
    overscan: 12,
  })
  const live = entries.filter((entry) => !gone.has(entry.name))
  const largest = Math.max(1, ...live.map((entry) => entry.size))
  const total = live.reduce((sum, entry) => sum + entry.size, 0)

  // One handler for the clicks and right clicks of every row, so the rows stay plain rows.
  function onPointer(event: React.MouseEvent) {
    const index = rowAt(event)
    const entry = entries[index]
    if (entry === undefined || gone.has(entry.name)) {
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
    // A click on a row opens it. The keyboard reaches the same through the checkbox and the
    // Actions button of each row, whose menu holds Open in Explorer.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions, jsx-a11y/click-events-have-key-events
    <div
      role="table"
      aria-label="Folders and files, largest first"
      aria-rowcount={entries.length + 1}
      onClick={onPointer}
      onContextMenu={onPointer}
      className="rounded-t-xl"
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
                gone={gone.has(entry.name)}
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

/** The column headers of the Explorer list, without the columns that the width hides. */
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
