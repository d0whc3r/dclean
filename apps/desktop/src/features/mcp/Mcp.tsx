import { useQuery } from '@tanstack/react-query'

import { ViewHead } from '@/components/ViewHead'
import { Panel } from '@/features/analysis/Panels'
import { SectionPending } from '@/features/shell/NoScan'

import { mcpHeadline } from './mcp-data'
import { McpSettings } from './McpSettings'
import { McpSetup } from './McpSetup'
import { mcpCallsQuery, mcpStatsQuery, mcpStatusQuery } from './queries'
import { RecentCalls } from './RecentCalls'
import { Usage } from './Usage'

/** The MCP server: its settings, its setup, and the calls of the AI clients. */
export function Mcp() {
  const status = useQuery(mcpStatusQuery).data
  const stats = useQuery(mcpStatsQuery).data
  const calls = useQuery(mcpCallsQuery).data
  if (status === undefined || stats === undefined || calls === undefined) {
    return <SectionPending label="Reading the MCP settings and calls" />
  }
  return (
    <section aria-labelledby="mcp-h" className="grid content-start gap-4">
      <ViewHead id="mcp-h" title="MCP">
        {mcpHeadline(stats)}
      </ViewHead>
      <div className="grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] items-start gap-4 compact:grid-cols-1">
        <Panel title="Settings">
          <McpSettings config={status.config} />
        </Panel>
        <Panel title="Setup">
          <McpSetup status={status} stats={stats} />
        </Panel>
        <Usage stats={stats} />
      </div>
      <RecentCalls calls={calls} />
    </section>
  )
}
