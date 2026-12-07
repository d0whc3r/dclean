import type { DayFreed, GroupTotal } from '@dclean/api'
import { Toggle } from '@dclean/ui/components/toggle'
import { barX, barY, defineChart, text } from '@tanstack/charts'
import { Chart } from '@tanstack/charts/react'
import { scaleBand } from '@tanstack/charts/scales/band'
import { scaleLinear } from '@tanstack/charts/scales/linear'
import { tooltip } from '@tanstack/charts/tooltip'
import { useMemo, useState } from 'react'

import { Swatch } from '@/components/data'

import {
  BYTE_TICKS,
  dayBars,
  dayTooltip,
  ecoBars,
  ecoTooltip,
  freedSummary,
  PERMANENT,
  shortDay,
  TRASH,
} from './chart-data'

/**
 * The bytes freed on each day, the Trash part on top of the part freed for good, with a text
 * summary. The table of the days is its equivalent.
 */
export function FreedChart({ days }: { days: readonly DayFreed[] }) {
  const [cumulative, setCumulative] = useState(false)
  const rows = useMemo(() => dayBars(days, cumulative), [days, cumulative])
  const definition = useMemo(
    () =>
      defineChart({
        marks: [
          barY(rows, { x: 'day', y1: 0, y2: 'permanent_bytes', fill: PERMANENT, inset: 1 }),
          barY(rows, { x: 'day', y1: 'permanent_bytes', y2: 'freed_bytes', fill: TRASH, inset: 1 }),
        ],
        scales: {
          x: {
            scale: () => scaleBand().padding(0.1),
            axis: { ticks: { format: shortDay }, tickLabels: { thin: true } },
          },
          y: { scale: scaleLinear, nice: true, grid: true, axis: { ticks: BYTE_TICKS } },
        },
        focus: 'nearest-x',
        tooltip: { use: tooltip, content: dayTooltip },
      }),
    [rows],
  )
  const summary = freedSummary(days)
  return (
    <figure className="m-0 grid gap-2">
      {rows.length > 0 && (
        <>
          <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-sm">
            <span className="inline-flex items-center gap-2">
              <Swatch color={PERMANENT} /> Freed for good
            </span>
            <span className="inline-flex items-center gap-2">
              <Swatch color={TRASH} /> In the Trash
            </span>
            <Toggle
              variant="outline"
              size="sm"
              className="ms-auto"
              pressed={cumulative}
              onPressedChange={setCumulative}
            >
              Running total
            </Toggle>
          </div>
          <Chart
            definition={definition}
            height={220}
            initialWidth={640}
            ariaLabel={cumulative ? 'Running total of the space freed' : 'Space freed by day'}
            ariaDescription={summary}
          />
        </>
      )}
      <figcaption className="text-sm text-muted-foreground">{summary}</figcaption>
    </figure>
  )
}

/** The bytes freed for each ecosystem, named on the axis and labelled at the end of each bar. */
export function EcosystemChart({ groups }: { groups: readonly GroupTotal[] }) {
  const rows = useMemo(() => ecoBars(groups), [groups])
  const definition = useMemo(
    () =>
      defineChart({
        marks: [
          barX(rows, { x: 'freed_bytes', y: 'name', fill: (r) => r.color, inset: 1 }),
          text(rows, {
            x: 'freed_bytes',
            y: 'name',
            text: 'label',
            anchor: 'start',
            dx: 6,
            fill: 'var(--color-foreground)',
          }),
        ],
        scales: {
          x: { scale: scaleLinear, nice: true, grid: true, axis: { ticks: BYTE_TICKS } },
          y: {
            scale: () =>
              scaleBand()
                .domain(rows.map((r) => r.name))
                .padding(0.15),
          },
        },
        margin: { right: 72 },
        focus: 'nearest-y',
        tooltip: { use: tooltip, content: ecoTooltip },
      }),
    [rows],
  )
  const summary = rows.map((r) => `${r.name} ${r.label}`).join(', ')
  return (
    <figure className="m-0 grid gap-2">
      {rows.length > 0 && (
        <Chart
          definition={definition}
          height={Math.max(120, rows.length * 32 + 40)}
          initialWidth={480}
          ariaLabel="Space freed by ecosystem"
          ariaDescription={summary}
        />
      )}
      <figcaption className="text-sm text-muted-foreground">
        {rows.length > 0 ? `Freed by ecosystem: ${summary}.` : 'No ecosystem in this range.'}
      </figcaption>
    </figure>
  )
}
