import type { RuleView } from '@dclean/api'
import { useMemo } from 'react'

import { DataTable } from '@/components/data-table/DataTable'
import { TableToolbar } from '@/components/data-table/TableToolbar'
import { useDataTable } from '@/components/data-table/useDataTable'

import { useSetRuleEnabled } from './rule-actions'
import { ruleColumns } from './rule-columns'

const PINNING = { start: ['enabled'], end: [] }

/** The table of rules, with a switch that turns each rule on or off, and its search and column menu. */
export function RuleTable({ rules }: { rules: RuleView[] }) {
  'use no memo'
  const { mutate } = useSetRuleEnabled()
  const columns = useMemo(() => ruleColumns((id, enabled) => mutate({ id, enabled })), [mutate])
  const model = useDataTable({
    id: 'rules',
    rows: rules,
    columns,
    getRowId: (rule) => rule.id,
    pinning: PINNING,
  })
  return (
    <div className="grid gap-3">
      <TableToolbar model={model} label="Filter by rule, path, or command" />
      <DataTable label="Rules" model={model} rowHeight={44} />
    </div>
  )
}
