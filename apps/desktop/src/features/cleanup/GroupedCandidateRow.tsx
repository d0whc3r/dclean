import type { Candidate } from '@dclean/api'
import { Checkbox } from '@dclean/ui/components/checkbox'
import { cn } from '@dclean/ui/lib/utils'
import { SafetyBadge } from '@dclean/ui/patterns/safety'

import { RuleCell, ShortPath } from '@/components/data'
import { GONE_CELL, GonePath } from '@/components/data-table/GoneNote'
import { RowJobCell } from '@/components/JobStatus'

import { AgeBadge, CandidateSize, Proof } from './CandidateCells'
import { bulkSelectable, GUARDED_TITLE } from './grouping'

const ITEM_ROW =
  'group/row absolute inset-x-0 top-0 grid grid-cols-[40px_112px_180px_104px_minmax(160px,1fr)_auto] items-center border-b py-2 ps-6 pe-3 hover:bg-muted/50 data-[selected=true]:bg-info/15 aria-[current=true]:outline aria-[current=true]:outline-1 aria-[current=true]:outline-offset-[-1px] aria-[current=true]:outline-info'

export function GroupedCandidateRow({
  candidate,
  gone,
  selected,
  isCurrent,
  largestItem,
  sharedPrefix,
  ageDays,
  index,
  start,
  measureRef,
  onToggleSelect,
  onCurrent,
}: {
  candidate: Candidate
  /** The candidate left the list: the row keeps its place, and nothing acts on it. */
  gone: boolean
  selected: boolean
  isCurrent: boolean
  largestItem: number
  sharedPrefix: string
  ageDays: number | null
  index: number
  start: number
  measureRef: (node: HTMLDivElement | null) => void
  onToggleSelect: (checked: boolean) => void
  onCurrent: () => void
}) {
  return (
    <div
      ref={measureRef}
      data-index={index}
      data-selected={selected}
      role="row"
      aria-rowindex={index + 1}
      aria-disabled={gone || undefined}
      aria-current={isCurrent ? 'true' : undefined}
      className={ITEM_ROW}
      style={{ transform: `translateY(${start}px)` }}
    >
      <span
        role="cell"
        inert={gone}
        className={cn('relative z-10 flex items-center', gone && GONE_CELL)}
      >
        <Checkbox
          aria-label={`Select ${candidate.path}`}
          // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
          checked={selected}
          disabled={!bulkSelectable(candidate)}
          title={bulkSelectable(candidate) ? undefined : GUARDED_TITLE}
          onCheckedChange={onToggleSelect}
        />
      </span>
      <span role="cell" inert={gone} className={cn('flex justify-end px-2', gone && GONE_CELL)}>
        <CandidateSize candidate={candidate} largest={largestItem} />
      </span>
      <span role="cell" inert={gone} className={cn('min-w-0 px-2', gone && GONE_CELL)}>
        <RuleCell ecosystem={candidate.ecosystem}>{candidate.rule_name}</RuleCell>
        <Proof marker={candidate.marker ?? null} />
      </span>
      <span role="cell" inert={gone} className={cn('px-2', gone && GONE_CELL)}>
        <SafetyBadge safety={candidate.safety} />
      </span>
      <span role="cell" inert={gone} className={cn('min-w-0 px-2', gone && GONE_CELL)}>
        <button
          type="button"
          onClick={onCurrent}
          aria-label={`Show the details of ${candidate.path}`}
          className="flex w-full cursor-pointer items-center gap-2 text-left after:absolute after:inset-0 after:content-['']"
        >
          <span className="min-w-0 flex-1">
            <ShortPath path={candidate.path} prefix={sharedPrefix} />
          </span>
          {ageDays !== null && <AgeBadge days={ageDays} />}
        </button>
      </span>
      <span role="cell" inert={gone} className={cn('relative z-10 px-2', gone && GONE_CELL)}>
        {!gone && <RowJobCell path={candidate.path} />}
      </span>
      {gone && <GonePath path={candidate.path} />}
    </div>
  )
}
