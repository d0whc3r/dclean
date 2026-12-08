import type { McpStats } from '@dclean/api'

import { Panel, ShowData } from '@/features/analysis/Panels'

import { CallsChart } from './CallsChart'
import { DaysTable, ToolsTable } from './StatsTables'

/** The calls by day and by tool. */
export function Usage({ stats }: { stats: McpStats }) {
  return (
    <>
      <Panel title="Calls by day">
        <CallsChart days={stats.by_day} />
        <ShowData>
          <DaysTable stats={stats} />
        </ShowData>
      </Panel>
      <Panel title="By tool">
        <ToolsTable stats={stats} />
      </Panel>
    </>
  )
}
