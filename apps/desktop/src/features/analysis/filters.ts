import type { AnalysisFilter, DayFreed, HistoryMethod } from '@dclean/api'

const DAY_SECONDS = 86_400
const DAY_MS = DAY_SECONDS * 1000

/** The filter form of the Analysis section. An empty string does not filter. */
export interface AnalysisForm {
  /** The first day, "YYYY-MM-DD" (UTC). */
  from: string
  /** The last day, included, "YYYY-MM-DD" (UTC). */
  to: string
  method: '' | HistoryMethod
  ecosystem: string
  ruleId: string
  result: '' | 'ok' | 'failed'
  project: string
}

export const EMPTY_FORM: AnalysisForm = {
  from: '',
  to: '',
  method: '',
  ecosystem: '',
  ruleId: '',
  result: '',
  project: '',
}

/** Unix seconds at 00:00 UTC of a "YYYY-MM-DD" day, or null for an empty or invalid day. */
function daySeconds(day: string): number | null {
  const ms = Date.parse(`${day}T00:00:00Z`)
  return Number.isNaN(ms) ? null : ms / 1000
}

/** The `analysis` filter of the form. The `to` day counts in full. */
export function toFilter(form: AnalysisForm): AnalysisFilter {
  const to = daySeconds(form.to)
  const project = form.project.trim()
  return {
    since: daySeconds(form.from),
    until: to === null ? null : to + DAY_SECONDS,
    method: form.method === '' ? null : form.method,
    ecosystem: form.ecosystem === '' ? null : form.ecosystem,
    rule_id: form.ruleId === '' ? null : form.ruleId,
    ok: form.result === '' ? null : form.result === 'ok',
    project: project === '' ? null : project,
  }
}

/** Each day from the first to the last of `days`, with 0 for a day without cleanups. */
export function fillDays(days: readonly DayFreed[]): DayFreed[] {
  const first = days.at(0)
  const last = days.at(-1)
  if (first === undefined || last === undefined) {
    return []
  }
  const byDay = new Map(days.map((day) => [day.day, day]))
  const out: DayFreed[] = []
  for (let ms = Date.parse(first.day); ms <= Date.parse(last.day); ms += DAY_MS) {
    const day = new Date(ms).toISOString().slice(0, 10)
    out.push(byDay.get(day) ?? { day, freed_bytes: 0, trashed_bytes: 0, cleanups: 0, failures: 0 })
  }
  return out
}

/** The day with the most bytes freed, for the text summary of the chart. */
export function peakDay(days: readonly DayFreed[]): DayFreed | undefined {
  return days.toSorted((a, b) => b.freed_bytes - a.freed_bytes).at(0)
}
