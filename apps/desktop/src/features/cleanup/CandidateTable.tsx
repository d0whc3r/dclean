import type { Candidate } from '@dclean/api'
import { Card } from '@dclean/ui/components/card'

import { DataTable } from '@/components/data-table/DataTable'
import type { DataTableModel } from '@/components/data-table/useDataTable'
import { Boundary } from '@/components/Failure'

import { Empty } from './CleanupStates'

/**
 * The cleanup list, in a boundary so a failure stays in this panel. Only the rows in view are in
 * the DOM. Without rows it says why: nothing found, or the filters hide everything.
 */
export function CandidateTable({
  model,
  current,
  found,
  onClearFilters,
}: {
  model: DataTableModel<Candidate>
  current: string | null
  /** Whether the scan found any candidate. */
  found: boolean
  onClearFilters: () => void
}) {
  'use no memo'
  return (
    <Card className="overflow-hidden p-0">
      {model.table.getRowModel().rows.length === 0 ? (
        <Empty filtered={found} onClear={onClearFilters} />
      ) : (
        <Boundary>
          <DataTable label="Cleanable folders" model={model} rowHeight={56} current={current} />
        </Boundary>
      )}
    </Card>
  )
}
