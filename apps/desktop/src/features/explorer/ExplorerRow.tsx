import type { TreeEntry } from '@dclean/api'
import { cn } from '@dclean/ui/lib/utils'
import { File, Folder } from 'lucide-react'

import { GonePath } from '@/components/data-table/GoneNote'
import { formatBytes, percent } from '@/lib/format'

import { selectable, type EntryInfo } from './findings'
import type { MenuAnchor } from './menu-anchor'
import { FindingsMark, RowMenuButton, RowSelect, SectionLink } from './RowParts'

export const ROW_HEIGHT = 33
export const COLUMNS = 'grid grid-cols-(--tracks) items-center'
export const CELL = 'whitespace-nowrap px-3'

function ShareCell({ share, ofLargest }: { share: string; ofLargest: number }) {
  return (
    <span role="cell" className={CELL}>
      <span className="sr-only">{share}</span>
      <span
        aria-hidden="true"
        className="block h-2 min-w-px rounded-r-[2px] bg-info"
        style={{ width: `${ofLargest * 100}%` }}
      />
    </span>
  )
}

function CleanableCell({ bytes }: { bytes: number }) {
  return (
    <span role="cell" className={cn(CELL, 'text-right measured')}>
      {bytes > 0 ? formatBytes(bytes) : <span className="text-muted-foreground">none</span>}
    </span>
  )
}

export function ExplorerRow({
  entry,
  index,
  start,
  active,
  largest,
  total,
  info,
  gone,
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
  /** The entry left the folder: the row keeps its place, and nothing acts on it. */
  gone: boolean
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
      role="row"
      aria-rowindex={index + 2}
      aria-disabled={gone || undefined}
      aria-current={active ? 'true' : undefined}
      data-index={index}
      style={{ height: ROW_HEIGHT, transform: `translateY(${start}px)` }}
      className={cn(
        COLUMNS,
        'absolute inset-x-0 top-0 cursor-pointer border-b hover:bg-muted/50 aria-[current=true]:bg-info/15 aria-[current=true]:outline aria-[current=true]:outline-1 aria-[current=true]:outline-offset-[-1px] aria-[current=true]:outline-info',
      )}
    >
      {/* The cells stay in the grid of the row; opacity needs a box, so each cell takes it. */}
      <span inert={gone} className={cn('contents', gone && '*:opacity-45')}>
        <RowSelect
          name={entry.name}
          shown={findings.length > 0}
          checked={checked}
          off={readOnly || !selectable(info)}
          guarded={!readOnly && !selectable(info)}
          onToggle={onToggle}
        />
        <span role="cell" className="flex min-w-0 items-center gap-2 pe-3">
          <Icon aria-hidden="true" className="size-3 shrink-0 text-muted-foreground" />
          <span className="truncate" title={entry.name}>
            {entry.name}
          </span>
          {hidden.findings === false && <span className="ms-auto min-w-0 shrink-[2]">{mark}</span>}
        </span>
        <span
          role="cell"
          className={cn(CELL, 'text-right measured')}
          title={hidden.share === false ? `${share} of the folder` : undefined}
        >
          {formatBytes(entry.size)}
          {hidden.share === false && <span className="sr-only">, {share}</span>}
        </span>
        {hidden.share !== false && <ShareCell share={share} ofLargest={entry.size / largest} />}
        <CleanableCell bytes={entry.cleanable_bytes} />
        {hidden.findings !== false && (
          <span role="cell" className={cn(CELL, 'min-w-0')}>
            {mark}
          </span>
        )}
        <span role="cell">
          <RowMenuButton name={entry.name} onMenu={onMenu} />
        </span>
      </span>
      {gone && <GonePath path={info.path} />}
    </div>
  )
}
