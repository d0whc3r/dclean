import type { RuleView } from '@dclean/api'
import type { OnChangeFn, RowSelectionState } from '@tanstack/react-table'
import { useMemo, useState, type ReactNode } from 'react'

import { DataTable } from '@/components/data-table/DataTable'
import { TableToolbar } from '@/components/data-table/TableToolbar'
import { useDataTable } from '@/components/data-table/useDataTable'

import { useSetRuleEnabled } from './rule-actions'
import { ruleColumns } from './rule-columns'
import { RemoveDialog, type OnEdit } from './RuleActions'

const PINNING = { start: ['select', 'enabled'], end: ['actions'] }

/** The rules selected for export, by id, shared by the tables of both tabs. */
export interface Selection {
  selection: RowSelectionState
  onSelection: OnChangeFn<RowSelectionState>
  /** Opens the details of the rule `id`. */
  onDetails: (id: string) => void
}

/** The rule filters of the toolbar, shared by the tables of both tabs. */
export interface Filters {
  filters: ReactNode
  filtersActive: boolean
  onClearFilters: () => void
  /** Keeps the rows in place until it changes; see `useDataTable`. */
  keepKey: string | null
  goneNote: (rule: RuleView) => string
}

/**
 * The table of rules, with a check box that selects each rule for export, a switch that turns
 * each rule on or off, and its filter bar.
 */
export function RuleTable({
  rules,
  onEdit,
  selection,
  onSelection,
  onDetails,
  filters,
  filtersActive,
  onClearFilters,
  keepKey,
  goneNote,
}: Selection & Filters & { rules: RuleView[]; onEdit: OnEdit }) {
  'use no memo'
  const { mutate } = useSetRuleEnabled()
  const [removing, setRemoving] = useState<RuleView | null>(null)
  const columns = useMemo(
    () => ruleColumns((id, enabled) => mutate({ id, enabled }), onEdit, onDetails, setRemoving),
    [mutate, onEdit, onDetails],
  )
  const model = useDataTable({
    id: 'rules',
    rows: rules,
    columns,
    getRowId: (rule) => rule.id,
    pinning: PINNING,
    keepKey,
    goneNote,
    options: { state: { rowSelection: selection }, onRowSelectionChange: onSelection },
  })
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-3">
      <TableToolbar
        model={model}
        label="Filter by rule, path, or command"
        active={filtersActive}
        onClearAll={onClearFilters}
      >
        {filters}
      </TableToolbar>
      <DataTable label="Rules" model={model} rowHeight={44} />
      {removing !== null && <RemoveDialog rule={removing} onClose={() => setRemoving(null)} />}
    </div>
  )
}
