import type { RuleView } from '@dclean/api'
import type { OnChangeFn, RowSelectionState } from '@tanstack/react-table'
import { useMemo } from 'react'

import { DataTable } from '@/components/data-table/DataTable'
import { TableToolbar } from '@/components/data-table/TableToolbar'
import { useDataTable } from '@/components/data-table/useDataTable'

import { useSetRuleEnabled } from './rule-actions'
import { ruleColumns } from './rule-columns'
import type { OnEdit } from './RuleActions'

const PINNING = { start: ['select', 'enabled'], end: ['actions'] }

/** The rules selected for export, by id, shared by the tables of both tabs. */
export interface Selection {
  selection: RowSelectionState
  onSelection: OnChangeFn<RowSelectionState>
}

/**
 * The table of rules, with a check box that selects each rule for export, a switch that turns
 * each rule on or off, and its search and column menu.
 */
export function RuleTable({
  rules,
  onEdit,
  selection,
  onSelection,
}: Selection & { rules: RuleView[]; onEdit: OnEdit }) {
  'use no memo'
  const { mutate } = useSetRuleEnabled()
  const columns = useMemo(
    () => ruleColumns((id, enabled) => mutate({ id, enabled }), onEdit),
    [mutate, onEdit],
  )
  const model = useDataTable({
    id: 'rules',
    rows: rules,
    columns,
    getRowId: (rule) => rule.id,
    pinning: PINNING,
    options: { state: { rowSelection: selection }, onRowSelectionChange: onSelection },
  })
  return (
    <div className="grid gap-3">
      <TableToolbar model={model} label="Filter by rule, path, or command" />
      <DataTable label="Rules" model={model} rowHeight={44} />
    </div>
  )
}
