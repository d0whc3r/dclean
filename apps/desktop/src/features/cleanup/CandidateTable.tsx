import type { Candidate } from '@dclean/api'
import { Card } from '@dclean/ui/components/card'
import type { RowSelectionState } from '@tanstack/react-table'

import { DataTable } from '@/components/data-table/DataTable'
import type { DataTableModel } from '@/components/data-table/useDataTable'
import { Boundary } from '@/components/Failure'

import { Empty } from './CleanupStates'
import { GroupedCandidateTable } from './GroupedCandidateTable'
import type { CandidateGroup, GroupBy } from './grouping'

/**
 * The cleanup list, in a boundary so a failure stays in this panel. Only the rows in view are in
 * the DOM. Without rows it says why: nothing found, or the filters hide everything.
 */
export function CandidateTable({
  model,
  current,
  found,
  groupBy,
  groups,
  collapsed,
  selection,
  sharedPrefix,
  staleProjects,
  onToggleGroup,
  onSelectionChange,
  onCurrent,
  onClearFilters,
}: {
  model: DataTableModel<Candidate>
  current: string | null
  /** Whether the scan found any candidate. */
  found: boolean
  groupBy: GroupBy
  groups: readonly CandidateGroup[]
  collapsed: ReadonlySet<string>
  selection: Readonly<RowSelectionState>
  sharedPrefix: string
  staleProjects: ReadonlyMap<string, number>
  onToggleGroup: (key: string) => void
  onSelectionChange: (next: RowSelectionState) => void
  onCurrent: (path: string) => void
  onClearFilters: () => void
}) {
  'use no memo'
  return (
    <Card className="overflow-hidden p-0">
      {model.table.getRowModel().rows.length === 0 ? (
        <Empty filtered={found} onClear={onClearFilters} />
      ) : (
        <Boundary>
          {groupBy === 'flat' ? (
            <DataTable label="Cleanable folders" model={model} rowHeight={56} current={current} />
          ) : (
            <GroupedCandidateTable
              groups={groups}
              gone={model.kept.gone}
              collapsed={collapsed}
              selection={selection}
              current={current}
              sharedPrefix={sharedPrefix}
              staleProjects={staleProjects}
              onToggleGroup={onToggleGroup}
              onSelectionChange={onSelectionChange}
              onCurrent={onCurrent}
            />
          )}
        </Boundary>
      )}
    </Card>
  )
}
