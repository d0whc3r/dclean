import type { TreeEntry } from '@dclean/api'
import { cn } from '@dclean/ui/lib/utils'
import { File, Folder } from 'lucide-react'

import { formatBytes, percent } from '@/lib/format'

import { selectable, type EntryInfo } from './findings'
import type { MenuAnchor } from './menu-anchor'
import { FindingsMark, RowMenuButton, RowSelect, SectionLink } from './RowParts'

export const ROW_HEIGHT = 33
export const COLUMNS = 'grid grid-cols-(--tracks) items-center'
export const CELL = 'whitespace-nowrap px-3'

export function ExplorerRow({
  entry,
  index,
  start,
  active,
  largest,
  total,
  info,
  checked,
  readOnly,
  onToggle,
  onMenu,
  hidden,
}: {
  entry: TreeEntry
  index: number
  start: number
  active: boolean
  largest: number
  total: number
  info: EntryInfo
  checked: boolean
  readOnly: boolean
  onToggle: () => void
  onMenu: (anchor: MenuAnchor) => void
  /** The columns that the width hides; the findings then follow the name. */
  hidden: Partial<Record<string, boolean>>
}) {
  const Icon = entry.is_dir ? Folder : File
  const { findings, link } = info
  const share = percent(entry.size, total)
  const mark =
    findings.length > 0 ? (
      <FindingsMark info={info} />
    ) : (
      link !== null && <SectionLink link={link} name={entry.name} />
    )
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
      <RowSelect
        name={entry.name}
        shown={findings.length > 0}
        checked={checked}
        off={readOnly || !selectable(info)}
        guarded={!readOnly && !selectable(info)}
        onToggle={onToggle}
      />
      <span role="gridcell" className="flex min-w-0 items-center gap-2 pe-3">
        <Icon aria-hidden="true" className="size-3 shrink-0 text-muted-foreground" />
        <span className="truncate" title={entry.name}>
          {entry.name}
        </span>
        {hidden.findings === false && <span className="ms-auto min-w-0 shrink-[2]">{mark}</span>}
      </span>
      <span
        role="gridcell"
        className={cn(CELL, 'text-right measured')}
        title={hidden.share === false ? `${share} of the folder` : undefined}
      >
        {formatBytes(entry.size)}
        {hidden.share === false && <span className="sr-only">, {share}</span>}
      </span>
      {hidden.share !== false && (
        <span role="gridcell" className={CELL}>
          <span className="sr-only">{share}</span>
          <span
            aria-hidden="true"
            className="block h-2 min-w-px rounded-r-[2px] bg-info"
            style={{ width: `${(entry.size / largest) * 100}%` }}
          />
        </span>
      )}
      <span role="gridcell" className={cn(CELL, 'text-right measured')}>
        {entry.cleanable_bytes > 0 ? (
          formatBytes(entry.cleanable_bytes)
        ) : (
          <span className="text-muted-foreground">none</span>
        )}
      </span>
      {hidden.findings !== false && (
        <span role="gridcell" className={cn(CELL, 'min-w-0')}>
          {mark}
        </span>
      )}
      <span role="gridcell">
        <RowMenuButton name={entry.name} onMenu={onMenu} />
      </span>
    </div>
  )
}
