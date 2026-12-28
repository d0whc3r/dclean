import type { Candidate } from '@dclean/api'
import type { RowSelectionState } from '@tanstack/react-table'
import { useVirtualizer } from '@tanstack/react-virtual'
import { useCallback, useRef } from 'react'

import { useFillHeight } from '@/components/data-table/fill-height'

import { GroupedCandidateRow } from './GroupedCandidateRow'
import { CheckoutRow, GroupHeaderRow } from './GroupedRows'
import {
  type CandidateGroup,
  type GroupedRow,
  flattenGroups,
  groupCheckState,
  staleDaysFor,
  toggleGroupSelection,
} from './grouping'

const ROW_HEIGHT = { group: 48, checkout: 32, candidate: 56 } as const

/** `selection` with `candidate` selected when `checked`, else without it. */
function withItem(
  selection: Readonly<RowSelectionState>,
  candidate: Candidate,
  checked: boolean,
): RowSelectionState {
  const next = { ...selection }
  if (checked) {
    next[candidate.path] = true
  } else {
    delete next[candidate.path]
  }
  return next
}

function rowKey(row: GroupedRow): string {
  switch (row.kind) {
    case 'group':
      return `group:${row.group.key}`
    case 'checkout':
      return `checkout:${row.groupKey}:${row.checkout.path}`
    case 'candidate':
      return `item:${row.candidate.path}`
  }
}

interface GroupedCandidateTableProps {
  groups: readonly CandidateGroup[]
  /** The paths of the rows that left the list and keep their place. */
  gone: ReadonlySet<string>
  collapsed: ReadonlySet<string>
  selection: Readonly<RowSelectionState>
  current: string | null
  sharedPrefix: string
  staleProjects: ReadonlyMap<string, number>
  onToggleGroup: (key: string) => void
  onSelectionChange: (next: RowSelectionState) => void
  onCurrent: (path: string) => void
}

/**
 * Virtualized grouped view of cleanup candidates. Each group header carries a tri-state checkbox,
 * collapse toggle, aggregate size bar, item count, and safety breakdown.
 */
export function GroupedCandidateTable({
  groups,
  gone,
  collapsed,
  selection,
  current,
  sharedPrefix,
  staleProjects,
  onToggleGroup,
  onSelectionChange,
  onCurrent,
}: GroupedCandidateTableProps) {
  'use no memo'
  const scrollRef = useRef<HTMLDivElement>(null)
  const scrollElement = useCallback(() => scrollRef.current, [])
  useFillHeight(scrollElement)
  const flatRows = flattenGroups(groups, collapsed)
  const largestGroup = groups[0]?.totalSize ?? 1
  const largestItem = Math.max(
    1,
    ...groups.flatMap((group) => group.items.map((item) => item.size)),
  )

  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: flatRows.length,
    getScrollElement: scrollElement,
    estimateSize: (index) => ROW_HEIGHT[flatRows[index]?.kind ?? 'candidate'],
    getItemKey: (index) => {
      const row = flatRows[index]
      return row === undefined ? index : rowKey(row)
    },
    overscan: 8,
  })

  return (
    <div role="table" aria-label="Grouped cleanable folders" aria-rowcount={flatRows.length}>
      <div ref={scrollRef} role="presentation" className="overflow-x-hidden overflow-y-auto">
        <div role="rowgroup" className="relative" style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map((virtualItem) => {
            const row = flatRows[virtualItem.index]
            if (row === undefined) {
              return null
            }
            if (row.kind === 'checkout') {
              return (
                <CheckoutRow
                  key={rowKey(row)}
                  checkout={row.checkout}
                  sharedPrefix={sharedPrefix}
                  index={virtualItem.index}
                  start={virtualItem.start}
                  measureRef={virtualizer.measureElement}
                />
              )
            }
            if (row.kind === 'group') {
              return (
                <GroupHeaderRow
                  key={rowKey(row)}
                  group={row.group}
                  checkState={groupCheckState(row.group, selection)}
                  isCollapsed={collapsed.has(row.group.key)}
                  largestGroup={largestGroup}
                  sharedPrefix={sharedPrefix}
                  index={virtualItem.index}
                  start={virtualItem.start}
                  measureRef={virtualizer.measureElement}
                  onToggleCollapse={() => onToggleGroup(row.group.key)}
                  onToggleSelect={() =>
                    onSelectionChange(toggleGroupSelection(row.group, selection))
                  }
                />
              )
            }
            const { candidate } = row
            return (
              <GroupedCandidateRow
                key={rowKey(row)}
                candidate={candidate}
                gone={gone.has(candidate.path)}
                selected={Object.hasOwn(selection, candidate.path)}
                isCurrent={candidate.path === current}
                largestItem={largestItem}
                sharedPrefix={sharedPrefix}
                ageDays={staleDaysFor(candidate, staleProjects)}
                index={virtualItem.index}
                start={virtualItem.start}
                measureRef={virtualizer.measureElement}
                onToggleSelect={(checked) =>
                  onSelectionChange(withItem(selection, candidate, checked))
                }
                onCurrent={() => onCurrent(candidate.path)}
              />
            )
          })}
        </div>
      </div>
    </div>
  )
}
