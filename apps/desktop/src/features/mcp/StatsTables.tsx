import type { McpStats } from '@dclean/api'

import { SimpleTable } from '@/features/analysis/SimpleTable'
import { formatBytes, formatCount } from '@/lib/format'

import { formatTime } from './mcp-data'

/** The calls, errors, Trash bytes, and last call of each tool, the most called first. */
export function ToolsTable({ stats }: { stats: McpStats }) {
  return (
    <SimpleTable
      caption="MCP calls by tool"
      head={['Tool', 'Calls', 'Failed', 'Moved to the Trash', 'Last call']}
      empty="No tool was called yet."
      rows={stats.tools.map((t) => ({
        key: t.tool,
        cells: [
          <span key="tool" className="font-mono">
            {t.tool}
          </span>,
          formatCount(t.calls),
          formatCount(t.errors),
          formatBytes(t.trashed_bytes),
          formatTime(t.last_at),
        ],
      }))}
    />
  )
}

/** The table equivalent of the chart of the days. */
export function DaysTable({ stats }: { stats: McpStats }) {
  return (
    <SimpleTable
      caption="MCP calls by day"
      head={['Day', 'Calls', 'Failed', 'Moved to the Trash']}
      empty="No MCP call yet."
      rows={stats.by_day.map((d) => ({
        key: d.day,
        cells: [d.day, formatCount(d.calls), formatCount(d.errors), formatBytes(d.trashed_bytes)],
      }))}
    />
  )
}
