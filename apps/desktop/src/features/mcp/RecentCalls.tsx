import type { McpCall } from '@dclean/api'
import { Card } from '@dclean/ui/components/card'

import { DataTable } from '@/components/data-table/DataTable'
import { TableToolbar } from '@/components/data-table/TableToolbar'
import { useDataTable } from '@/components/data-table/useDataTable'

import { COLUMNS } from './call-columns'

const SORT_BY_TIME = [{ id: 'when', desc: true }]

function CallsTable({ calls }: { calls: McpCall[] }) {
  'use no memo'
  const model = useDataTable({
    id: 'mcp-calls',
    rows: calls,
    columns: COLUMNS,
    getRowId: (call) => String(call.id),
    initialSort: SORT_BY_TIME,
  })
  return (
    <Card className="grid grid-cols-[minmax(0,1fr)] gap-3 p-4">
      <h2 className="text-lg">Recent calls</h2>
      <TableToolbar model={model} label="Filter by tool, arguments, or result" />
      <DataTable label="Recent MCP calls" model={model} rowHeight={40} />
    </Card>
  )
}

/** The newest MCP tool calls, or what to do when there is none. */
export function RecentCalls({ calls }: { calls: McpCall[] }) {
  if (calls.length === 0) {
    return (
      <Card className="grid gap-2 p-4">
        <h2 className="text-lg">Recent calls</h2>
        <p className="text-muted-foreground">
          No MCP call yet. Register the server in Claude Code and ask it to scan a folder.
        </p>
      </Card>
    )
  }
  return <CallsTable calls={calls} />
}
