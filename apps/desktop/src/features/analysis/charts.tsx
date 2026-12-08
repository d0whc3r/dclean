import type { DayFreed } from '@dclean/api'
import { Toggle } from '@dclean/ui/components/toggle'
import { barX, barY, defineChart, text } from '@tanstack/charts'
import { Chart } from '@tanstack/charts/react'
import { scaleBand } from '@tanstack/charts/scales/band'
import { scaleLinear } from '@tanstack/charts/scales/linear'
import { tooltip } from '@tanstack/charts/tooltip'
import { type ReactNode, useMemo, useState } from 'react'

import { Swatch } from '@/components/data'

import {
  type Bar,
  barTooltip,
  BYTE_TICKS,
  dayBars,
  dayTooltip,
  freedDescription,
  METHOD_COLOR,
  shortDay,
} from './chart-data'

/** The legend rows of a chart: a swatch and a word, so a color never stands alone. */
export function Legend({ items, children }: { items: [string, string][]; children?: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2 text-sm">
      {items.map(([color, label]) => (
        <span key={label} className="inline-flex items-center gap-2">
          <Swatch color={color} /> {label}
        </span>
      ))}
      {children}
    </div>
  )
}

/**
 * The bytes freed on each day, split by method: deleted, freed by a clean command, and moved to
 * the Trash on top. The table of the days is its equivalent.
 */
export function FreedChart({ days, label }: { days: readonly DayFreed[]; label: string }) {
  const [cumulative, setCumulative] = useState(false)
  const rows = useMemo(() => dayBars(days, cumulative), [days, cumulative])
  const definition = useMemo(
    () =>
      defineChart({
        marks: [
          barY(rows, { x: 'day', y1: 0, y2: 'deleted_bytes', fill: METHOD_COLOR.delete, inset: 1 }),
          barY(rows, {
            x: 'day',
            y1: 'deleted_bytes',
            y2: 'permanent_bytes',
            fill: METHOD_COLOR.command,
            inset: 1,
          }),
          barY(rows, {
            x: 'day',
            y1: 'permanent_bytes',
            y2: 'freed_bytes',
            fill: METHOD_COLOR.trash,
            inset: 1,
          }),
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
  if (rows.length === 0) {
    return null
  }
  return (
    <>
      <Legend
        items={[
          [METHOD_COLOR.delete, 'Deleted'],
          [METHOD_COLOR.command, 'Clean command'],
          [METHOD_COLOR.trash, 'In the Trash'],
        ]}
      >
        <Toggle
          variant="outline"
          size="sm"
          className="ms-auto"
          pressed={cumulative}
          onPressedChange={setCumulative}
        >
          Running total
        </Toggle>
      </Legend>
      <Chart
        definition={definition}
        height={220}
        initialWidth={640}
        ariaLabel={cumulative ? 'Running total of the space freed, by method' : label}
        ariaDescription={freedDescription(days, cumulative)}
      />
    </>
  )
}

/**
 * Horizontal bars, largest first, each labelled with its value at its end. A negative value
 * grows left from 0, so one chart shows growth and shrink.
 */
export function BarsChart({ bars, label }: { bars: readonly Bar[]; label: string }) {
  const definition = useMemo(
    () =>
      defineChart({
        marks: [
          barX(bars, { x1: 0, x2: 'value', y: 'name', fill: (b) => b.color, inset: 1 }),
          text(bars, {
            x: (b) => Math.max(0, b.value),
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
                .domain(bars.map((b) => b.name))
                .padding(0.15),
          },
        },
        margin: { right: 96 },
        focus: 'nearest-y',
        tooltip: { use: tooltip, content: barTooltip },
      }),
    [bars],
  )
  if (bars.length === 0) {
    return null
  }
  return (
    <Chart
      definition={definition}
      height={Math.max(120, bars.length * 32 + 40)}
      initialWidth={480}
      ariaLabel={label}
      ariaDescription={bars.map((b) => `${b.name} ${b.label}`).join(', ')}
    />
  )
}
