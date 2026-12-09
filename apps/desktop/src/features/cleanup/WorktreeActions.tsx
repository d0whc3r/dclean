import type { Worktree } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { CheckCheck } from 'lucide-react'

import { CollapseAllButton } from '@/components/data-table/CollapseAllButton'
import type { DataTableModel } from '@/components/data-table/useDataTable'
import { Choice } from '@/components/filters/FilterSelect'
import { formatBytes, formatCount, sumSizes } from '@/lib/format'

type GroupBy = 'none' | 'repo' | 'state'

const GROUP_OPTIONS: readonly { value: GroupBy; label: string }[] = [
  { value: 'none', label: 'Flat list' },
  { value: 'repo', label: 'Group by repository' },
  { value: 'state', label: 'Group by state' },
]

function groupByOf(grouping: readonly string[]): GroupBy {
  const first = grouping[0]
  return first === 'repo' || first === 'state' ? first : 'none'
}

/**
 * The actions on the worktree table: a button that selects each finished worktree that the
 * filters show, the grouping, and the button that collapses or expands every group.
 */
export function WorktreeActions({ model }: { model: DataTableModel<Worktree> }) {
  'use no memo'
  const { table } = model
  const finished = table.getFilteredRowModel().rows.filter((row) => row.getCanSelect())
  const groupBy = groupByOf(table.state.grouping)
  return (
    <>
      <Button
        variant="outline"
        size="sm"
        disabled={finished.length === 0}
        onClick={() =>
          table.setRowSelection((now) => ({
            ...now,
            ...Object.fromEntries(finished.map((row) => [row.id, true])),
          }))
        }
      >
        <CheckCheck aria-hidden="true" />
        Select {formatCount(finished.length)} finished (
        {formatBytes(sumSizes(finished.map((row) => row.original)))})
      </Button>
      <Choice
        label="Group by"
        value={groupBy}
        options={GROUP_OPTIONS}
        className="w-48"
        onChange={(next) => table.setGrouping(next === 'none' ? [] : [next])}
      />
      {groupBy !== 'none' && (
        <CollapseAllButton
          allCollapsed={!table.getIsSomeRowsExpanded()}
          onExpandAll={() => table.toggleAllRowsExpanded(true)}
          onCollapseAll={() => table.toggleAllRowsExpanded(false)}
        />
      )}
    </>
  )
}
