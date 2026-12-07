import type { Candidate } from '@dclean/api'
import { Checkbox } from '@dclean/ui/components/checkbox'
import { cn } from '@dclean/ui/lib/utils'
import { SafetyBadge } from '@dclean/ui/patterns/safety'
import { useVirtualizer } from '@tanstack/react-virtual'
import { useRef } from 'react'

import { PathText, RuleCell } from '@/components/data'
import { Boundary } from '@/components/Failure'
import { ecoColor } from '@/lib/ecosystems'
import { formatBytes } from '@/lib/format'

const ROW_HEIGHT = 56
const COLUMNS = 'grid grid-cols-[2.5rem_7rem_minmax(10rem,14rem)_7rem_minmax(0,1fr)] items-center'
const CELL = 'px-3'

interface CandidateTableProps {
  rows: Candidate[]
  largest: number
  selected: ReadonlySet<string>
  current: string | null
  onToggle: (path: string, on: boolean) => void
  onToggleAll: (on: boolean) => void
  onCurrent: (path: string) => void
}

function Proof({ marker }: { marker: string | null }) {
  return (
    <span className="block text-xs text-muted-foreground">
      {marker === null ? (
        'tool cache'
      ) : (
        <>
          next to <span className="measured text-foreground/80">{marker}</span>
        </>
      )}
    </span>
  )
}

/** The cleanup list: one row per candidate, with only the rows in view in the DOM. */
function CandidateGrid({
  rows,
  largest,
  selected,
  current,
  onToggle,
  onToggleAll,
  onCurrent,
}: CandidateTableProps) {
  // The virtualizer changes in place, so React Compiler memoization would keep stale rows.
  'use no memo'
  const scrollRef = useRef<HTMLDivElement>(null)
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 8,
  })
  const selectedShown = rows.filter((row) => selected.has(row.path)).length

  return (
    <div role="table" aria-label="Cleanable folders, largest first" aria-rowcount={rows.length + 1}>
      <div
        role="row"
        aria-rowindex={1}
        className={cn(COLUMNS, 'border-b py-2 text-xs font-medium text-muted-foreground')}
      >
        <span role="columnheader" className="ps-4">
          <Checkbox
            aria-label="Select all shown"
            // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
            checked={rows.length > 0 && selectedShown === rows.length}
            indeterminate={selectedShown > 0 && selectedShown < rows.length}
            onCheckedChange={onToggleAll}
          />
        </span>
        <span role="columnheader" className={cn(CELL, 'text-right')}>
          Size
        </span>
        <span role="columnheader" className={CELL}>
          Rule
        </span>
        <span role="columnheader" className={CELL}>
          Safety
        </span>
        <span role="columnheader" className={CELL}>
          Path
        </span>
      </div>
      <div
        ref={scrollRef}
        role="presentation"
        className="max-h-[calc(100dvh-16rem)] min-h-64 overflow-auto"
      >
        <div role="rowgroup" className="relative" style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map((virtualRow) => {
            const row = rows[virtualRow.index]
            if (row === undefined) {
              return null
            }
            return (
              <CandidateRow
                key={row.path}
                row={row}
                index={virtualRow.index}
                start={virtualRow.start}
                isSelected={selected.has(row.path)}
                isCurrent={row.path === current}
                largest={largest}
                onToggle={onToggle}
                onCurrent={onCurrent}
              />
            )
          })}
        </div>
      </div>
    </div>
  )
}

interface CandidateRowProps {
  row: Candidate
  index: number
  start: number
  isSelected: boolean
  isCurrent: boolean
  largest: number
  onToggle: (path: string, on: boolean) => void
  onCurrent: (path: string) => void
}

function CandidateRow(props: CandidateRowProps) {
  const { row, index, start, isSelected, isCurrent, largest, onToggle, onCurrent } = props
  return (
    <div
      role="row"
      aria-rowindex={index + 2}
      aria-current={isCurrent ? 'true' : undefined}
      style={{ height: ROW_HEIGHT, transform: `translateY(${start}px)` }}
      className={cn(
        COLUMNS,
        'absolute inset-x-0 top-0 border-b hover:bg-muted/50 aria-[current=true]:outline aria-[current=true]:outline-1 aria-[current=true]:outline-offset-[-1px] aria-[current=true]:outline-info',
        isSelected && 'bg-info/15 hover:bg-info/15',
      )}
    >
      <span role="cell" className="relative z-10 ps-4">
        <Checkbox
          aria-label={`Select ${row.path}`}
          // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
          checked={isSelected}
          onCheckedChange={(checked) => onToggle(row.path, checked)}
        />
      </span>
      <span role="cell" className={cn(CELL, 'grid justify-items-end gap-1')}>
        <span className="measured">{formatBytes(row.size)}</span>
        <span className="h-1 w-[72px] overflow-hidden rounded-sm bg-border">
          <span
            className="block h-full rounded-r-sm"
            style={{
              width: `${Math.max(2, (row.size / largest) * 100)}%`,
              background: ecoColor(row.ecosystem),
            }}
          />
        </span>
      </span>
      <span role="cell" className={cn(CELL, 'min-w-0')}>
        <RuleCell ecosystem={row.ecosystem}>{row.rule_name}</RuleCell>
        <Proof marker={row.marker} />
      </span>
      <span role="cell" className={CELL}>
        <SafetyBadge safety={row.safety} />
      </span>
      <span role="cell" className={cn(CELL, 'min-w-0')}>
        <button
          type="button"
          onClick={() => onCurrent(row.path)}
          aria-label={`Show the details of ${row.path}`}
          className="line-clamp-2 cursor-pointer text-left after:absolute after:inset-0 after:content-['']"
        >
          <PathText path={row.path} />
        </button>
      </span>
    </div>
  )
}

/** CandidateGrid in a boundary, so a failure stays in this panel. */
export function CandidateTable(props: Parameters<typeof CandidateGrid>[0]) {
  return (
    <Boundary>
      <CandidateGrid {...props} />
    </Boundary>
  )
}
