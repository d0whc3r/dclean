import type { Worktree } from '@dclean/api'
import {
  functionalUpdate,
  type ExpandedState,
  type GroupingState,
  type RowSelectionState,
} from '@tanstack/react-table'
import { GitBranch } from 'lucide-react'
import { useMemo, useState } from 'react'

import { EmptyState } from '@/components/data'
import { DataTable } from '@/components/data-table/DataTable'
import { useDataTable } from '@/components/data-table/useDataTable'

import { worktreeColumns } from './worktree-columns'
import { WorktreeFilters } from './WorktreeFilters'
import { WorktreeGroupRow } from './WorktreeGroupRow'

/** Finished worktrees first, then the largest. */
const SORT_BY_STATE = [
  { id: 'state', desc: false },
  { id: 'size', desc: true },
]
const PINNING = { start: ['select'], end: ['actions'] }

/**
 * The linked worktrees, finished ones first, with the state, its evidence, the branch, and the
 * main repository. Only a finished worktree can be selected.
 */
export function WorktreeTable({
  rows,
  keepKey,
  selection,
  onSelection,
  onExplore,
}: {
  rows: Worktree[]
  /** Keeps the rows in place until it changes; see `useDataTable`. */
  keepKey: string | null
  selection: RowSelectionState
  onSelection: (next: RowSelectionState) => void
  onExplore: (path: string) => void
}) {
  'use no memo'
  const columns = useMemo(() => worktreeColumns(rows, onExplore), [rows, onExplore])
  const [grouping, setGrouping] = useState<GroupingState>(['repo'])
  const [expanded, setExpanded] = useState<ExpandedState>(true)
  const model = useDataTable({
    id: 'worktrees',
    rows,
    columns,
    getRowId: (w) => w.path,
    initialSort: SORT_BY_STATE,
    pinning: PINNING,
    keepKey,
    goneNote: () => 'Removed',
    options: {
      enableRowSelection: (row) => row.original.cleanable,
      // The grouped column keeps its place, and a new scan keeps the groups open or closed.
      groupedColumnMode: false,
      autoResetExpanded: false,
      state: { rowSelection: selection, grouping, expanded },
      onRowSelectionChange: (updater) => onSelection(functionalUpdate(updater, selection)),
      onGroupingChange: setGrouping,
      onExpandedChange: setExpanded,
    },
  })
  if (rows.length === 0 && model.kept.gone.size === 0) {
    return (
      <EmptyState icon={GitBranch} title="No linked worktrees">
        The last scan found no linked Git worktree. A worktree that <code>git worktree add</code>{' '}
        made shows here.
      </EmptyState>
    )
  }
  return (
    <>
      <WorktreeFilters model={model} />
      <DataTable
        label="Linked worktrees"
        model={model}
        rowHeight={56}
        renderGroup={(row) => (
          <WorktreeGroupRow
            row={row}
            gone={model.kept.gone}
            selection={selection}
            onSelection={onSelection}
          />
        )}
      />
    </>
  )
}
