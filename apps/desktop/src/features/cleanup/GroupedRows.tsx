import type { Candidate } from '@dclean/api'
import { Checkbox } from '@dclean/ui/components/checkbox'
import { SafetyBadge } from '@dclean/ui/patterns/safety'
import { ChevronDown, ChevronRight, GitBranch } from 'lucide-react'

import { RuleCell, ShortPath, Swatch } from '@/components/data'
import { RowJobCell } from '@/components/JobStatus'
import { ecoColor } from '@/lib/ecosystems'
import { formatBytes, formatCount } from '@/lib/format'

import { AgeBadge, CandidateSize, Proof, SafetySummary } from './CandidateCells'
import {
  bulkSelectable,
  GUARDED_TITLE,
  type CandidateGroup,
  type CheckoutGroup,
  type GroupCheckState,
} from './grouping'

const CHECKOUT_ROW =
  'group/row absolute inset-x-0 top-0 flex items-center gap-2 border-b bg-muted/20 py-1.5 ps-10 pe-4 text-xs text-muted-foreground'

/** What decides a project group, for a person. */
function sourceText(group: CandidateGroup): string | null {
  switch (group.source) {
    case 'git': {
      const n = group.checkouts.length
      return `Git, ${formatCount(n)} ${n === 1 ? 'checkout' : 'checkouts'}`
    }
    case 'marker':
      return 'Project folder, no Git'
    case 'folder':
      return 'Folder'
    case null:
      return null
  }
}

const GROUP_ROW =
  'absolute inset-x-0 top-0 flex items-center gap-3 border-b bg-muted/40 px-4 py-2 hover:bg-muted/70'

const ITEM_ROW =
  'group/row absolute inset-x-0 top-0 grid grid-cols-[40px_112px_180px_104px_minmax(160px,1fr)_auto] items-center border-b py-2 ps-6 pe-3 hover:bg-muted/50 data-[selected=true]:bg-info/15 aria-[current=true]:outline aria-[current=true]:outline-1 aria-[current=true]:outline-offset-[-1px] aria-[current=true]:outline-info'

export function GroupHeaderRow({
  group,
  checkState,
  isCollapsed,
  largestGroup,
  sharedPrefix,
  index,
  start,
  measureRef,
  onToggleCollapse,
  onToggleSelect,
}: {
  group: CandidateGroup
  checkState: GroupCheckState
  isCollapsed: boolean
  largestGroup: number
  sharedPrefix: string
  index: number
  start: number
  measureRef: (node: HTMLDivElement | null) => void
  onToggleCollapse: () => void
  onToggleSelect: () => void
}) {
  const barBackground = group.ecosystem === null ? undefined : ecoColor(group.ecosystem)
  const displaySubtitle =
    group.subtitle !== null && sharedPrefix.length > 0 && group.subtitle.startsWith(sharedPrefix)
      ? group.subtitle.slice(sharedPrefix.length)
      : group.subtitle

  return (
    <div
      ref={measureRef}
      data-index={index}
      role="row"
      aria-rowindex={index + 1}
      className={GROUP_ROW}
      style={{ transform: `translateY(${start}px)` }}
    >
      <Checkbox
        aria-label={`Select all in ${group.label}`}
        // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
        checked={checkState === 'checked'}
        indeterminate={checkState === 'indeterminate'}
        onCheckedChange={onToggleSelect}
      />
      <button
        type="button"
        aria-expanded={!isCollapsed}
        aria-label={`${isCollapsed ? 'Expand' : 'Collapse'} ${group.label}`}
        onClick={onToggleCollapse}
        className="flex min-w-0 flex-1 cursor-pointer items-center gap-2 text-left"
      >
        {isCollapsed ? (
          <ChevronRight aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
        ) : (
          <ChevronDown aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
        )}
        {group.ecosystem !== null && <Swatch color={ecoColor(group.ecosystem)} />}
        <span className="truncate font-medium text-foreground">{group.label}</span>
        {displaySubtitle !== null && (
          <span className="truncate font-mono text-xs text-muted-foreground/70 narrow:hidden">
            {displaySubtitle}
          </span>
        )}
        <span className="shrink-0 rounded bg-background/80 px-1.5 py-0.5 text-xs text-muted-foreground">
          <span className="measured">{formatCount(group.items.length)}</span>{' '}
          {group.items.length === 1 ? 'item' : 'items'}
        </span>
        {sourceText(group) !== null && (
          <span
            className="shrink-0 text-xs text-muted-foreground compact:hidden"
            title={group.reason ?? undefined}
          >
            {sourceText(group)}
          </span>
        )}
      </button>
      <div className="shrink-0 narrow:hidden">
        <SafetySummary counts={group.safetyCounts} />
      </div>
      <div className="grid shrink-0 justify-items-end gap-1">
        <span className="measured text-sm font-medium">{formatBytes(group.totalSize)}</span>
        <span className="h-1 w-[72px] overflow-hidden rounded-sm bg-border">
          <span
            className="block h-full rounded-r-sm bg-foreground/45"
            style={{
              width: `${Math.max(2, (group.totalSize / Math.max(1, largestGroup)) * 100)}%`,
              background: barBackground,
            }}
          />
        </span>
      </div>
    </div>
  )
}

/** One checkout (main or linked worktree) of a Git project group, with its totals. */
export function CheckoutRow({
  checkout,
  sharedPrefix,
  index,
  start,
  measureRef,
}: {
  checkout: CheckoutGroup
  sharedPrefix: string
  index: number
  start: number
  measureRef: (node: HTMLDivElement | null) => void
}) {
  const n = checkout.items.length
  return (
    <div
      ref={measureRef}
      data-index={index}
      role="row"
      aria-rowindex={index + 1}
      className={CHECKOUT_ROW}
      style={{ transform: `translateY(${start}px)` }}
    >
      <GitBranch aria-hidden="true" className="size-3.5 shrink-0" />
      <span role="cell" className="min-w-0 flex-1 truncate">
        <span className="sr-only">Checkout </span>
        <ShortPath path={checkout.path} prefix={sharedPrefix} />
      </span>
      <span role="cell" className="shrink-0">
        <span className="measured">{formatCount(n)}</span> {n === 1 ? 'item' : 'items'}
      </span>
      <span
        role="cell"
        className="w-[72px] shrink-0 text-right measured font-medium text-foreground"
      >
        {formatBytes(checkout.totalSize)}
      </span>
    </div>
  )
}

export function GroupedCandidateRow({
  candidate,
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
      aria-current={isCurrent ? 'true' : undefined}
      className={ITEM_ROW}
      style={{ transform: `translateY(${start}px)` }}
    >
      <span role="cell" className="relative z-10 flex items-center">
        <Checkbox
          aria-label={`Select ${candidate.path}`}
          // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
          checked={selected}
          disabled={!bulkSelectable(candidate)}
          title={bulkSelectable(candidate) ? undefined : GUARDED_TITLE}
          onCheckedChange={onToggleSelect}
        />
      </span>
      <span role="cell" className="flex justify-end px-2">
        <CandidateSize candidate={candidate} largest={largestItem} />
      </span>
      <span role="cell" className="min-w-0 px-2">
        <RuleCell ecosystem={candidate.ecosystem}>{candidate.rule_name}</RuleCell>
        <Proof marker={candidate.marker ?? null} />
      </span>
      <span role="cell" className="px-2">
        <SafetyBadge safety={candidate.safety} />
      </span>
      <span role="cell" className="min-w-0 px-2">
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
      <span role="cell" className="relative z-10 px-2">
        <RowJobCell path={candidate.path} />
      </span>
    </div>
  )
}
