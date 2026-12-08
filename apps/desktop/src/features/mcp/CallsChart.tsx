import type { McpDay } from '@dclean/api'
import { barY, defineChart } from '@tanstack/charts'
import { Chart } from '@tanstack/charts/react'
import { scaleBand } from '@tanstack/charts/scales/band'
import { scaleLinear } from '@tanstack/charts/scales/linear'
import { tooltip } from '@tanstack/charts/tooltip'
import { useMemo } from 'react'

import { Swatch } from '@/components/data'
import { shortDay } from '@/features/analysis/chart-data'

import { callBars, callsSummary, callsTooltip, FAILED_CALLS, OK_CALLS } from './mcp-data'

/** The MCP calls of each day, the failed part on top, with a text summary. */
export function CallsChart({ days }: { days: readonly McpDay[] }) {
  const rows = useMemo(() => callBars(days), [days])
  const definition = useMemo(
    () =>
      defineChart({
        marks: [
          barY(rows, { x: 'day', y1: 0, y2: 'ok', fill: OK_CALLS, inset: 1 }),
          barY(rows, { x: 'day', y1: 'ok', y2: 'calls', fill: FAILED_CALLS, inset: 1 }),
        ],
        scales: {
          x: {
            scale: () => scaleBand().padding(0.1),
            axis: { ticks: { format: shortDay }, tickLabels: { thin: true } },
          },
          y: { scale: scaleLinear, nice: true, grid: true, axis: { ticks: { count: 4 } } },
        },
        focus: 'nearest-x',
        tooltip: { use: tooltip, content: callsTooltip },
      }),
    [rows],
  )
  const summary = callsSummary(days)
  return (
    <figure className="m-0 grid gap-2">
      {rows.length > 0 && (
        <>
          <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-sm">
            <span className="inline-flex items-center gap-2">
              <Swatch color={OK_CALLS} /> Succeeded
            </span>
            <span className="inline-flex items-center gap-2">
              <Swatch color={FAILED_CALLS} /> Failed
            </span>
          </div>
          <Chart
            definition={definition}
            height={200}
            initialWidth={640}
            ariaLabel="MCP calls by day"
            ariaDescription={summary}
          />
        </>
      )}
      <figcaption className="text-sm text-muted-foreground">{summary}</figcaption>
    </figure>
  )
}
