import type { DayFreed, GroupTotal } from '@dclean/api'
import { barX, barY, defineChart } from '@tanstack/charts'
import { Chart } from '@tanstack/charts/react'
import { scaleBand } from '@tanstack/charts/scales/band'
import { scaleLinear } from '@tanstack/charts/scales/linear'
import { useMemo } from 'react'

import { ecoName } from '@/lib/ecosystems'
import { formatBytes, formatCount } from '@/lib/format'

import { fillDays, peakDay } from './filters'

const BAR = 'var(--color-primary)'
const TICKS = { count: 4, format: (bytes: number) => formatBytes(bytes) }

/** The bytes freed on each day, with a text summary. The table of the days is its equivalent. */
export function FreedChart({ days }: { days: readonly DayFreed[] }) {
  const rows = useMemo(() => fillDays(days), [days])
  const definition = useMemo(
    () =>
      defineChart({
        marks: [barY(rows, { x: 'day', y: 'freed_bytes', fill: BAR, inset: 1 })],
        scales: {
          x: { scale: () => scaleBand().padding(0.1), axis: { label: 'Day (UTC)' } },
          y: { scale: scaleLinear, nice: true, grid: true, axis: { ticks: TICKS } },
        },
      }),
    [rows],
  )
  const peak = peakDay(days)
  const summary =
    peak === undefined
      ? 'No space freed in this range.'
      : `${formatCount(days.length)} days with cleanups from ${rows[0]?.day} to ${rows.at(-1)?.day}. The most space, ${formatBytes(peak.freed_bytes)}, was freed on ${peak.day}.`
  return (
    <figure className="m-0 grid gap-2">
      {peak !== undefined && (
        <Chart
          definition={definition}
          height={220}
          initialWidth={640}
          ariaLabel="Space freed by day"
          ariaDescription={summary}
        />
      )}
      <figcaption className="text-sm text-muted-foreground">{summary}</figcaption>
    </figure>
  )
}

/** The bytes freed for each ecosystem, labelled on the axis, so colour is not the only signal. */
export function EcosystemChart({ groups }: { groups: readonly GroupTotal[] }) {
  const rows = useMemo(
    () => groups.map((g) => ({ name: ecoName(g.key), freed_bytes: g.freed_bytes })),
    [groups],
  )
  const definition = useMemo(
    () =>
      defineChart({
        marks: [barX(rows, { x: 'freed_bytes', y: 'name', fill: BAR, inset: 1 })],
        scales: {
          x: { scale: scaleLinear, nice: true, grid: true, axis: { ticks: TICKS } },
          y: {
            scale: () =>
              scaleBand()
                .domain(rows.map((r) => r.name))
                .padding(0.15),
          },
        },
      }),
    [rows],
  )
  const summary = rows.map((r) => `${r.name} ${formatBytes(r.freed_bytes)}`).join(', ')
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
