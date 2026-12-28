import type { Candidate } from '@dclean/api'
import { functionalUpdate } from '@tanstack/react-table'
import { useMemo } from 'react'

import { useDataTable, type DataTableModel } from '@/components/data-table/useDataTable'

import { candidateColumns } from './candidate-columns'
import { queryFilter } from './filters'
import { bulkSelectable } from './grouping'
import { useCandidatesKeepKey } from './queries'
import { setFilters, setRowSelection, useCleanupView } from './view'

const SORT_BY_SIZE = [{ id: 'size', desc: true }]
const PINNING = { start: ['select'], end: ['path'] }

/**
 * The cleanup table. Its filters and selection live in the cleanup view, so the GUI link sees
 * them; the sort and the column layout are saved per table.
 */
export function useCandidateTable(
  candidates: Candidate[],
  onCurrent: (path: string) => void,
  sharedPrefix: string,
  staleProjects: ReadonlyMap<string, number>,
): DataTableModel<Candidate> {
  'use no memo'
  const { filters, rowSelection } = useCleanupView()
  const largest = candidates[0]?.size ?? 1
  const columns = useMemo(
    () => candidateColumns(largest, onCurrent, sharedPrefix, staleProjects),
    [largest, onCurrent, sharedPrefix, staleProjects],
  )
  return useDataTable({
    id: 'cleanup',
    rows: candidates,
    columns,
    getRowId: (row) => row.path,
    initialSort: SORT_BY_SIZE,
    pinning: PINNING,
    keepKey: useCandidatesKeepKey(),
    options: {
      globalFilterFn: queryFilter,
      enableRowSelection: (row) => bulkSelectable(row.original),
      state: { ...filters, rowSelection },
      onGlobalFilterChange: (updater) =>
        setFilters((prev) => ({
          ...prev,
          globalFilter: String(functionalUpdate(updater, prev.globalFilter) ?? ''),
        })),
      onColumnFiltersChange: (updater) =>
        setFilters((prev) => ({
          ...prev,
          columnFilters: functionalUpdate(updater, prev.columnFilters),
        })),
      onRowSelectionChange: setRowSelection,
    },
  })
}
