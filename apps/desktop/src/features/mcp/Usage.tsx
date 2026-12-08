import type { McpStats } from '@dclean/api'

import { Days, Panel } from '@/features/analysis/Panels'

import { CallsChart } from './CallsChart'
import { DaysTable, ToolsTable } from './StatsTables'

/** The calls by day and by tool. */
export function Usage({ stats }: { stats: McpStats }) {
  return (
    <>
      <Panel title="Calls by day">
        <CallsChart days={stats.by_day} />
        <Days>
          <DaysTable stats={stats} />
        </Days>
      </Panel>
      <Panel title="By tool">
        <ToolsTable stats={stats} />
      </Panel>
    </>
  )
}
