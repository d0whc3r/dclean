import type { DayFreed, GroupTotal } from '@dclean/api'
import type { ChartPoint } from '@tanstack/charts'

import { ecoColor, ecoName } from '@/lib/ecosystems'
import { formatBytes, formatCount } from '@/lib/format'

import { fillDays, peakDay } from './filters'

/** The rows, labels, and tooltips of the Analysis charts. */

export const PERMANENT = 'var(--color-primary)'
export const TRASH = 'var(--color-mark-trash)'
export const BYTE_TICKS = { count: 4, format: (bytes: number) => formatBytes(bytes) }

export function dayTooltip(points: readonly ChartPoint<DayBar>[]) {
  const d = points[0]?.datum
  if (d === undefined) {
    return { rows: [] }
  }
  return {
    title: d.day,
    rows: [
      { label: 'Freed for good', value: formatBytes(d.permanent_bytes), color: PERMANENT },
      { label: 'In the Trash', value: formatBytes(d.trashed_bytes), color: TRASH },
      { label: 'Cleanups', value: formatCount(d.cleanups) },
      { label: 'Failures', value: formatCount(d.failures) },
    ],
  }
}

export function freedSummary(days: readonly DayFreed[]): string {
  const peak = peakDay(days)
  if (peak === undefined) {
    return 'No space freed in this range.'
  }
  return `${formatCount(days.length)} ${days.length === 1 ? 'day' : 'days'} with cleanups from ${days[0]?.day} to ${days.at(-1)?.day}. The most space, ${formatBytes(peak.freed_bytes)}, was freed on ${peak.day}.`
}

/** One bar of the chart of the days: the Trash part sits on the permanent part. */
export interface DayBar extends DayFreed {
  /** The bytes freed for good: deleted, or freed by a clean command. */
  permanent_bytes: number
}

/** The bars of `days`, each day filled, as daily values or as running totals. */
export function dayBars(days: readonly DayFreed[], cumulative: boolean): DayBar[] {
  const total = { freed_bytes: 0, trashed_bytes: 0, cleanups: 0, failures: 0 }
  return fillDays(days).map((day) => {
    const sum = cumulative ? total : { freed_bytes: 0, trashed_bytes: 0, cleanups: 0, failures: 0 }
    sum.freed_bytes += day.freed_bytes
    sum.trashed_bytes += day.trashed_bytes
    sum.cleanups += day.cleanups
    sum.failures += day.failures
    return {
      day: day.day,
      freed_bytes: sum.freed_bytes,
      trashed_bytes: sum.trashed_bytes,
      cleanups: sum.cleanups,
      failures: sum.failures,
      permanent_bytes: sum.freed_bytes - sum.trashed_bytes,
    }
  })
}

const SHORT_DAY = new Intl.DateTimeFormat('en', { month: 'short', day: 'numeric', timeZone: 'UTC' })

/** "2026-12-07" as "Dec 7", for the ticks of the axis. */
export function shortDay(day: string): string {
  return SHORT_DAY.format(Date.parse(`${day}T00:00:00Z`))
}

export interface EcoBar {
  key: string
  name: string
  color: string
  freed_bytes: number
  label: string
  share: string
  cleanups: number
  failures: number
}

export function ecoTooltip(points: readonly ChartPoint<EcoBar>[]) {
  const e = points[0]?.datum
  if (e === undefined) {
    return { rows: [] }
  }
  return {
    title: e.name,
    color: e.color,
    rows: [
      { label: 'Freed', value: `${e.label} (${e.share})` },
      { label: 'Cleanups', value: formatCount(e.cleanups) },
      { label: 'Failures', value: formatCount(e.failures) },
    ],
  }
}

const PERCENT = new Intl.NumberFormat('en', { style: 'percent', maximumFractionDigits: 1 })

export function ecoBars(groups: readonly GroupTotal[]): EcoBar[] {
  const total = groups.reduce((sum, g) => sum + g.freed_bytes, 0)
  return groups.map((g) => ({
    key: g.key,
    name: ecoName(g.key),
    color: ecoColor(g.key),
    freed_bytes: g.freed_bytes,
    label: formatBytes(g.freed_bytes),
    share: PERCENT.format(total === 0 ? 0 : g.freed_bytes / total),
    cleanups: g.cleanups,
    failures: g.failures,
  }))
}
