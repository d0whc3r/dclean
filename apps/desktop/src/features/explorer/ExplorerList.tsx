import type { TreeEntry } from '@dclean/api'
import { cn } from '@dclean/ui/lib/utils'
import { Link } from '@tanstack/react-router'
import { useVirtualizer } from '@tanstack/react-virtual'
import { File, Folder } from 'lucide-react'
import { useCallback, useRef } from 'react'
import type * as React from 'react'

import { useFillHeight } from '@/components/data-table/fill-height'
import { Boundary } from '@/components/Failure'
import { formatBytes, percent } from '@/lib/format'

import type { EntryLink } from './entry-link'

const ROW_HEIGHT = 33
const COLUMNS = 'grid grid-cols-[minmax(0,1fr)_6.5rem_25%_6.5rem_8rem] items-center'
const CELL = 'whitespace-nowrap px-3'

interface ExplorerListProps {
  entries: TreeEntry[]
  active: number
  onActive: (index: number) => void
  onOpen: (entry: TreeEntry) => void
  onUp: () => void
  /** The section that cleans an entry, for the link of its row. */
  linkOf: (entry: TreeEntry) => EntryLink | null
}

/**
 * The children of the current folder as a keyboard grid: Up and Down move, Enter opens, Backspace
 * goes up a level. Only the rows in view are in the DOM.
 */
function ExplorerGrid({ entries, active, onActive, onOpen, onUp, linkOf }: ExplorerListProps) {
  // The virtualizer changes in place, so React Compiler memoization would keep stale rows.
  'use no memo'
  const scrollRef = useRef<HTMLDivElement>(null)
  const scrollElement = useCallback(() => scrollRef.current, [])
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
    const current = entries[active]
    if (event.key === 'ArrowDown') {
      move(active + 1)
    } else if (event.key === 'ArrowUp') {
      move(active - 1)
    } else if (event.key === 'Enter' && current !== undefined) {
      onOpen(current)
    } else if (event.key === 'Backspace') {
      onUp()
    } else {
      return
    }
    event.preventDefault()
  }

  // One handler for the clicks of every row, so the rows stay plain rows of the grid.
  function onClick(event: React.MouseEvent) {
    const row =
      event.target instanceof Element ? event.target.closest<HTMLElement>('[data-index]') : null
    const index = Number(row?.dataset.index)
    const entry = entries[index]
    if (entry !== undefined) {
      onActive(index)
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
      onClick={onClick}
      className="rounded-t-xl focus-visible:outline-offset-[-2px]"
    >
      <ExplorerHeader />
      <div ref={scrollRef} role="presentation" className="overflow-auto">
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
                link={linkOf(entry)}
              />
            )
          })}
        </div>
      </div>
    </div>
  )
}

/** The column headers of the Explorer grid. */
function ExplorerHeader() {
  return (
    <div
      role="row"
      aria-rowindex={1}
      className={cn(COLUMNS, 'border-b py-2 text-xs font-medium text-muted-foreground')}
    >
      <span role="columnheader" className="ps-4 pe-3">
        Name
      </span>
      <span role="columnheader" className={cn(CELL, 'text-right')}>
        Size
      </span>
      <span role="columnheader" className={CELL}>
        Share
      </span>
      <span role="columnheader" className={cn(CELL, 'text-right')}>
        Cleanable
      </span>
      <span role="columnheader" className={CELL}>
        <span className="sr-only">Clean in</span>
      </span>
    </div>
  )
}

const LINK_SECTION: Record<EntryLink['to'], string> = {
  '/cleanup': 'Cleanup',
  '/caches': 'Tool caches',
  '/apps': 'Apps',
}

function ExplorerRow({
  entry,
  index,
  start,
  active,
  largest,
  total,
  link,
}: {
  link: EntryLink | null
  entry: TreeEntry
  index: number
  start: number
  active: boolean
  largest: number
  total: number
}) {
  const Icon = entry.is_dir ? Folder : File
  return (
    <div
      id={`explorer-row-${index}`}
      role="row"
      aria-rowindex={index + 2}
      aria-selected={active}
      data-index={index}
      style={{ height: ROW_HEIGHT, transform: `translateY(${start}px)` }}
      className={cn(
        COLUMNS,
        'absolute inset-x-0 top-0 cursor-pointer border-b hover:bg-muted/50 aria-selected:bg-info/15 aria-selected:outline aria-selected:outline-1 aria-selected:outline-offset-[-1px] aria-selected:outline-info',
      )}
    >
      <span role="gridcell" className="flex min-w-0 items-center gap-2 ps-4 pe-3">
        <Icon aria-hidden="true" className="size-3 shrink-0 text-muted-foreground" />
        <span className="truncate">{entry.name}</span>
      </span>
      <span role="gridcell" className={cn(CELL, 'text-right measured')}>
        {formatBytes(entry.size)}
      </span>
      <span role="gridcell" className={CELL}>
        <span className="sr-only">{percent(entry.size, total)}</span>
        <span
          aria-hidden="true"
          className="block h-2 min-w-px rounded-r-[2px] bg-info"
          style={{ width: `${(entry.size / largest) * 100}%` }}
        />
      </span>
      <span role="gridcell" className={cn(CELL, 'text-right measured')}>
        {entry.cleanable_bytes > 0 ? (
          formatBytes(entry.cleanable_bytes)
        ) : (
          <span className="text-muted-foreground">none</span>
        )}
      </span>
      <span role="gridcell" className={CELL}>
        {link !== null && (
          <Link
            to={link.to}
            search={{ path: link.path }}
            // The row opens its folder on a click; the link goes to the section instead.
            onClick={(event) => event.stopPropagation()}
            onKeyDown={(event) => event.stopPropagation()}
            aria-label={`${link.to === '/apps' ? 'Uninstall' : 'Clean'} ${entry.name} in ${LINK_SECTION[link.to]}`}
            className="text-xs text-foreground/80 underline hover:text-foreground"
          >
            In {LINK_SECTION[link.to]}
          </Link>
        )}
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
