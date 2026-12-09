import { Button } from '@dclean/ui/components/button'
import type { RowData } from '@tanstack/react-table'
import { ListFilter, Rows3 } from 'lucide-react'

import { EmptyState } from '@/components/data'

import type { DataTableModel } from './useDataTable'

/** The table without a row to show: its filters hide every row, or it has none. */
export function NoRows<T extends RowData>({ model }: { model: DataTableModel<T> }) {
  'use no memo'
  const { table } = model
  if (table.getCoreRowModel().rows.length === 0) {
    return (
      <EmptyState icon={Rows3} title="Nothing to show">
        This list has no rows.
      </EmptyState>
    )
  }
  return (
    <EmptyState
      icon={ListFilter}
      title="Nothing matches the filters"
      action={
        <Button
          variant="outline"
          onClick={() => {
            table.resetGlobalFilter(true)
            table.resetColumnFilters(true)
          }}
        >
          Clear filters
        </Button>
      }
    >
      The search or the column filters hide every row.
    </EmptyState>
  )
}
