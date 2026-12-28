import type { RowData } from '@tanstack/react-table'
import type { ReactNode } from 'react'

import { FilterBar } from '@/components/filters/FilterBar'

import { ColumnsMenu } from './ColumnsMenu'
import { countLive } from './kept-rows'
import type { DataTableModel } from './useDataTable'

/** The filter bar of a table: its search, which sets its global filter, its filters, and its column menu. */
export function TableToolbar<T extends RowData>({
  model,
  label,
  active,
  onClearAll,
  children,
}: {
  model: DataTableModel<T>
  /** The name and placeholder of the search, such as `Filter by path`. */
  label: string
  /** Whether a filter in `children` differs from its default. */
  active?: boolean
  /** Puts the filters in `children` back to their defaults. */
  onClearAll?: () => void
  children?: ReactNode
}) {
  'use no memo'
  const { table, kept } = model
  return (
    <FilterBar
      label={label}
      query={typeof table.state.globalFilter === 'string' ? table.state.globalFilter : ''}
      onQuery={(query) => table.setGlobalFilter(query)}
      active={active}
      onClearAll={onClearAll}
      shown={countLive(table.getFilteredRowModel().rows, kept.gone)}
      total={countLive(table.getCoreRowModel().rows, kept.gone)}
      actions={<ColumnsMenu model={model} />}
    >
      {children}
    </FilterBar>
  )
}
