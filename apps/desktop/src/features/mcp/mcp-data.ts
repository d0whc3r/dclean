import type { McpCall, McpDay, McpStats } from '@dclean/api'
import type { ChartPoint } from '@tanstack/charts'

import { formatBytes, formatCount } from '@/lib/format'

/** The rows, labels, and tooltips of the MCP chart. */

export const OK_CALLS = 'var(--color-info)'
export const FAILED_CALLS = 'var(--color-destructive)'

/** One bar of the chart of the days: the failed calls sit on the calls that succeeded. */
export interface CallBar extends McpDay {
  ok: number
}

export function callBars(days: readonly McpDay[]): CallBar[] {
  return days.map((day) => ({ ...day, ok: day.calls - day.errors }))
}

/** The result of a call as one sentence. A failed call can have no error text. */
export function callResult(call: McpCall): string {
  return call.ok ? 'Succeeded' : `Failed: ${call.error ?? 'no message'}`
}

export function callsTooltip(points: readonly ChartPoint<CallBar>[]) {
  const d = points[0]?.datum
  if (d === undefined) {
    return { rows: [] }
  }
  return {
    title: d.day,
    rows: [
      { label: 'Succeeded', value: formatCount(d.ok), color: OK_CALLS },
      { label: 'Failed', value: formatCount(d.errors), color: FAILED_CALLS },
      { label: 'Moved to the Trash', value: formatBytes(d.trashed_bytes) },
    ],
  }
}

export function callsSummary(days: readonly McpDay[]): string {
  const peak = days.toSorted((a, b) => b.calls - a.calls).at(0)
  if (peak === undefined) {
    return 'No MCP call yet.'
  }
  return `${formatCount(days.length)} ${days.length === 1 ? 'day' : 'days'} with calls from ${days[0]?.day} to ${days.at(-1)?.day}. The most calls, ${formatCount(peak.calls)}, were on ${peak.day}.`
}

const TIME = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' })

/** An RFC 3339 time in the local time zone. */
export function formatTime(at: string): string {
  return TIME.format(new Date(at))
}

/** The sentence under the title of the MCP tab: the totals and the last call. */
export function mcpHeadline(stats: McpStats): string {
  const last = stats.last_call
  if (last == null) {
    return 'No AI client called the MCP server yet.'
  }
  return `${formatCount(stats.calls)} calls by AI clients, ${formatCount(stats.errors)} failed. ${formatBytes(stats.trashed_bytes)} moved to the Trash through MCP. The last call was ${last.tool} on ${formatTime(last.at)}${last.ok ? '' : ', and it failed'}.`
}
