import type { Candidate, DayFreed, GroupDelta, Regrowth } from '@dclean/api'
import type { ChartPoint } from '@tanstack/charts'

import { ecoColor, ecoName, SAFETY_COLOR } from '@/lib/ecosystems'
import { formatBytes, formatCount } from '@/lib/format'

import { fillDays } from './filters'

/** The rows, labels, and tooltips of the Analysis charts. */

/** The colors of the methods: a delete is permanent, a command frees for good, the Trash waits. */
export const METHOD_COLOR = {
  delete: 'var(--color-destructive)',
  command: 'var(--color-primary)',
  trash: 'var(--color-mark-trash)',
} as const
export const SAFETY_LEGEND: [string, string][] = [
  [SAFETY_COLOR.safe, 'Safe'],
  [SAFETY_COLOR.caution, 'Caution'],
  [SAFETY_COLOR.dangerous, 'Dangerous'],
]
export const BYTE_TICKS = {
  count: 4,
  format: (bytes: number) => (bytes < 0 ? signed(bytes) : formatBytes(bytes)),
}
export const PERCENT = new Intl.NumberFormat('en', { style: 'percent', maximumFractionDigits: 0 })
const DAY_MS = 86_400_000
/** The longest bar lists. */
const TOP = 12

/** One bar of the chart of the days: deleted, then freed by a command, then in the Trash. */
export interface DayBar extends DayFreed {
  deleted_bytes: number
  /** The bytes freed for good: deleted, or freed by a clean command. */
  permanent_bytes: number
}

export function dayTooltip(points: readonly ChartPoint<DayBar>[]) {
  const d = points[0]?.datum
  if (d === undefined) {
    return { rows: [] }
  }
  return {
    title: d.day,
    rows: [
      { label: 'Deleted', value: formatBytes(d.deleted_bytes), color: METHOD_COLOR.delete },
      { label: 'Clean command', value: formatBytes(d.command_bytes), color: METHOD_COLOR.command },
      { label: 'In the Trash', value: formatBytes(d.trashed_bytes), color: METHOD_COLOR.trash },
      { label: 'Cleanups', value: formatCount(d.cleanups) },
      { label: 'Failures', value: formatCount(d.failures) },
    ],
  }
}

const zero = () => ({
  freed_bytes: 0,
  trashed_bytes: 0,
  command_bytes: 0,
  cleanups: 0,
  failures: 0,
})

/** The bytes of `d` that a cleanup deleted: neither moved to the Trash nor freed by a command. */
export function deletedBytes(d: Pick<DayFreed, 'freed_bytes' | 'trashed_bytes' | 'command_bytes'>) {
  return d.freed_bytes - d.trashed_bytes - d.command_bytes
}

/** The bars of `days`, each day filled, as daily values or as running totals. */
export function dayBars(days: readonly DayFreed[], cumulative: boolean): DayBar[] {
  const total = zero()
  return fillDays(days).map((day) => {
    const sum = cumulative ? total : zero()
    sum.freed_bytes += day.freed_bytes
    sum.trashed_bytes += day.trashed_bytes
    sum.command_bytes += day.command_bytes
    sum.cleanups += day.cleanups
    sum.failures += day.failures
    return {
      day: day.day,
      freed_bytes: sum.freed_bytes,
      trashed_bytes: sum.trashed_bytes,
      command_bytes: sum.command_bytes,
      cleanups: sum.cleanups,
      failures: sum.failures,
      deleted_bytes: deletedBytes(sum),
      permanent_bytes: sum.freed_bytes - sum.trashed_bytes,
    }
  })
}

/** The totals of the period, by method; the zero day when `days` is empty. */
export function periodTotal(days: readonly DayFreed[]): DayBar {
  return dayBars(days, true).at(-1) ?? { day: '', ...zero(), deleted_bytes: 0, permanent_bytes: 0 }
}

/** The text equivalent of the chart of the days: the period and the split by method. */
export function freedDescription(days: readonly DayFreed[], cumulative: boolean): string {
  const first = days.at(0)?.day
  const last = days.at(-1)?.day
  if (first === undefined || last === undefined) {
    return 'No space freed in this period.'
  }
  const t = periodTotal(days)
  const split = `${formatBytes(t.deleted_bytes)} deleted, ${formatBytes(t.command_bytes)} by clean commands, and ${formatBytes(t.trashed_bytes)} moved to the Trash`
  return cumulative
    ? `Running total of the space freed from ${first} to ${last}. It reaches ${formatBytes(t.freed_bytes)}: ${split}.`
    : `Space freed each day from ${first} to ${last}, ${formatBytes(t.freed_bytes)} in all: ${split}.`
}

const SHORT_DAY = new Intl.DateTimeFormat('en', { month: 'short', day: 'numeric', timeZone: 'UTC' })

/** "2026-12-07" as "Dec 7", for the ticks of the axis. */
export function shortDay(day: string): string {
  return SHORT_DAY.format(Date.parse(`${day.slice(0, 10)}T00:00:00Z`))
}

/** One horizontal bar: its name on the axis, its value as a direct label, its tooltip rows. */
export interface Bar {
  key: string
  name: string
  value: number
  color: string
  label: string
  tip: { label: string; value: string }[]
}

export function barTooltip(points: readonly ChartPoint<Bar>[]) {
  const b = points[0]?.datum
  return b === undefined ? { rows: [] } : { title: b.name, color: b.color, rows: b.tip }
}

/** A cleanable rule of the last scan, with its ecosystem and safety. */
export interface RuleSpace {
  key: string
  ecosystem: string
  safety: Candidate['safety']
  name: string
  /** Disk usage, as the scan counts it for its cleanable total. */
  bytes: number
  items: number
  /** A tool cache of `list_caches`, which the Caches view lists, not Cleanup. */
  cache: boolean
}

/** The rule name with its ecosystem in front, unless the name starts with it. */
function ruleName(c: Candidate): string {
  const eco = ecoName(c.ecosystem)
  return c.rule_name.startsWith(eco) ? c.rule_name : `${eco} · ${c.rule_name}`
}

/** The disk usage of each rule of the candidates and the caches, largest first. */
export function ruleSpace(
  candidates: readonly Candidate[],
  caches: readonly Candidate[],
): RuleSpace[] {
  const byRule = new Map<string, RuleSpace>()
  const items = [
    ...candidates.map((c) => ({ c, cache: false })),
    ...caches.map((c) => ({ c, cache: true })),
  ]
  for (const { c, cache } of items) {
    const rule = byRule.get(c.rule_id) ?? {
      key: c.rule_id,
      ecosystem: c.ecosystem,
      safety: c.safety,
      name: ruleName(c),
      bytes: 0,
      items: 0,
      cache,
    }
    rule.bytes += c.size
    rule.items += 1
    byRule.set(c.rule_id, rule)
  }
  return [...byRule.values()].filter((r) => r.bytes > 0).toSorted((a, b) => b.bytes - a.bytes)
}

/** The bars of the largest rules, colored by safety. */
export function spaceBars(rules: readonly RuleSpace[]): Bar[] {
  const total = rules.reduce((sum, r) => sum + r.bytes, 0)
  return rules.slice(0, TOP).map((r) => ({
    key: r.key,
    name: r.name,
    value: r.bytes,
    color: SAFETY_COLOR[r.safety],
    label: formatBytes(r.bytes),
    tip: [
      {
        label: 'Cleanable',
        value: `${formatBytes(r.bytes)} (${PERCENT.format(r.bytes / total)})`,
      },
      { label: 'Safety', value: r.safety },
      { label: 'Items', value: formatCount(r.items) },
    ],
  }))
}

/** A change in bytes with its sign. */
export function signed(bytes: number): string {
  if (bytes === 0) {
    return '0 B'
  }
  return signOf(bytes) + formatBytes(Math.abs(bytes))
}

/** The sign of a change, with the U+2212 minus sign; none for 0. */
export function signOf(n: number): string {
  if (n > 0) {
    return '+'
  }
  return n < 0 ? '−' : ''
}

/** The changed groups of a scan comparison, as bars that grow right and shrink left. */
export function changeBars(groups: readonly GroupDelta[], ecosystems: boolean): Bar[] {
  return groups
    .filter((g) => g.delta.change !== 0)
    .slice(0, TOP)
    .map((g) => ({
      key: g.key,
      name: ecosystems ? ecoName(g.key) : g.key,
      value: g.delta.change,
      color: ecoColor(ecosystems ? g.key : null),
      label: signed(g.delta.change),
      tip: [
        { label: 'Now', value: formatBytes(g.delta.current) },
        { label: 'Before', value: formatBytes(g.delta.previous) },
        { label: 'Change', value: signed(g.delta.change) },
      ],
    }))
}

/** How fast the space of the projects that a rule cleaned came back. */
export interface RuleRegrowth {
  key: string
  ecosystem: string
  bytes: number
  projects: number
  /** The regrown bytes for each day between the clean and the scan. */
  per_day: number
}

/** The regrowth of each rule, fastest first. A scan on the day of the clean counts as one day. */
// ponytail: a project cleaned by several rules counts for the rule of its last clean only; per-rule bytes need rules in the scan snapshots.
export function ruleRegrowth(rows: readonly Regrowth[]): RuleRegrowth[] {
  const byRule = new Map<string, RuleRegrowth>()
  for (const r of rows) {
    const days = Math.max(1, (Date.parse(r.scanned_at) - Date.parse(r.cleaned_at)) / DAY_MS)
    const rule = byRule.get(r.rule_id) ?? {
      key: r.rule_id,
      ecosystem: r.ecosystem,
      bytes: 0,
      projects: 0,
      per_day: 0,
    }
    rule.bytes += r.cleanable_bytes
    rule.projects += 1
    rule.per_day += r.cleanable_bytes / days
    byRule.set(r.rule_id, rule)
  }
  return [...byRule.values()].toSorted((a, b) => b.per_day - a.per_day)
}

export function regrowthBars(rules: readonly RuleRegrowth[]): Bar[] {
  return rules.slice(0, TOP).map((r) => ({
    key: r.key,
    name: r.key,
    value: r.per_day,
    color: ecoColor(r.ecosystem),
    label: `${formatBytes(r.per_day)}/day`,
    tip: [
      { label: 'Regrown', value: formatBytes(r.bytes) },
      { label: 'Speed', value: `${formatBytes(r.per_day)} per day` },
      { label: 'Projects', value: formatCount(r.projects) },
    ],
  }))
}
