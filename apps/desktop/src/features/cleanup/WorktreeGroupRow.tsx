import type { Worktree } from '@dclean/api'
import { Checkbox } from '@dclean/ui/components/checkbox'
import type { Safety } from '@dclean/ui/patterns/safety'
import type { Row, RowSelectionState } from '@tanstack/react-table'
import { ChevronDown, ChevronRight } from 'lucide-react'

import type { Features } from '@/components/data-table/features'
import { formatBytes, formatCount, sumSizes } from '@/lib/format'

import { SafetySummary } from './CandidateCells'
import { STATE_LABEL } from './worktree-columns'

function isSafety(value: unknown): value is Safety {
  return value === 'safe' || value === 'caution' || value === 'dangerous'
}

/** The name of a group: the folder name of its main repository, or the name of its level. */
function groupLabel(row: Row<Features, Worktree>): string {
  const value = row.groupingValue
  if (isSafety(value)) {
    return STATE_LABEL[value]
  }
  return String(value).split('/').at(-1) ?? String(value)
}

/**
 * The header of a group of worktrees: a check box that selects its finished worktrees, the
 * button that collapses it, its name, its count, its levels, and its size on disk.
 */
export function WorktreeGroupRow({
  row,
  gone,
  selection,
  onSelection,
}: {
  row: Row<Features, Worktree>
  /** The ids of the removed worktrees, which the header does not count. */
  gone: ReadonlySet<string>
  selection: RowSelectionState
  onSelection: (next: RowSelectionState) => void
}) {
  'use no memo'
  const leaves = row.getLeafRows().filter((leaf) => !gone.has(leaf.id))
  const finished = leaves.filter((leaf) => leaf.getCanSelect())
  const picked = finished.filter((leaf) => Object.hasOwn(selection, leaf.id)).length
  const counts: Record<Safety, number> = { safe: 0, caution: 0, dangerous: 0 }
  for (const leaf of leaves) {
    counts[leaf.getValue<Safety>('state')] += 1
  }
  const label = groupLabel(row)
  const expanded = row.getIsExpanded()

  function select(on: boolean) {
    const next = { ...selection }
    for (const leaf of finished) {
      if (on) {
        next[leaf.id] = true
      } else {
        delete next[leaf.id]
      }
    }
    onSelection(next)
  }

  return (
    <>
      <Checkbox
        aria-label={`Select the finished worktrees of ${label}`}
        // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
        checked={finished.length > 0 && picked === finished.length}
        indeterminate={picked > 0 && picked < finished.length}
        disabled={finished.length === 0}
        title={finished.length === 0 ? 'No finished worktree in this group' : undefined}
        onCheckedChange={select}
      />
      <button
        type="button"
        aria-expanded={expanded}
        aria-label={`${expanded ? 'Collapse' : 'Expand'} ${label}`}
        onClick={() => row.toggleExpanded()}
        className="flex min-w-0 flex-1 cursor-pointer items-center gap-2 text-left"
      >
        {expanded ? (
          <ChevronDown aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
        ) : (
          <ChevronRight aria-hidden="true" className="size-4 shrink-0 text-muted-foreground" />
        )}
        <span className="truncate font-medium text-foreground">{label}</span>
        {row.groupingColumnId === 'repo' && (
          <span className="truncate font-mono text-xs text-muted-foreground/70 narrow:hidden">
            {String(row.groupingValue)}
          </span>
        )}
        <span className="shrink-0 rounded bg-background/80 px-1.5 py-0.5 text-xs text-muted-foreground">
          <span className="measured">{formatCount(leaves.length)}</span>{' '}
          {leaves.length === 1 ? 'worktree' : 'worktrees'}
        </span>
      </button>
      <div className="shrink-0 narrow:hidden">
        <SafetySummary counts={counts} labels={STATE_LABEL} />
      </div>
      <span className="shrink-0 measured text-sm font-medium">
        {formatBytes(sumSizes(leaves.map((leaf) => leaf.original)))}
      </span>
    </>
  )
}
