import type { Analysis, Candidate, GroupDelta, RuleFailures, ScanDiff } from '@dclean/api'

import { FILTER_COLUMN, matchesColumn, matchesQuery } from '@/features/cleanup/filters'
import { ecoName } from '@/lib/ecosystems'
import { formatBytes, formatCount } from '@/lib/format'

import { type Bar, PERCENT, periodTotal, type RuleRegrowth, shortDay, signed } from './chart-data'
import type { AnalysisForm } from './filters'

// The findings of the Analysis section: the scope filters, the titles, and the best action.

/** The candidates or caches of the last scan that the scope filters of `form` keep, as Cleanup filters them. */
export function inScope(items: readonly Candidate[], form: AnalysisForm): Candidate[] {
  const ecosystem = (c: Candidate) =>
    form.ecosystem === '' || matchesColumn(c, FILTER_COLUMN.ecosystem, form.ecosystem)
  const rule = (c: Candidate) => form.ruleId === '' || c.rule_id === form.ruleId
  return items.filter((c) => matchesQuery(c, form.project) && ecosystem(c) && rule(c))
}

/** The groups of a scan comparison that the scope keeps: projects when a project filters. */
export function diffInScope(
  diff: ScanDiff,
  form: AnalysisForm,
): { groups: GroupDelta[]; ecosystems: boolean } {
  const project = form.project.trim().toLowerCase()
  if (project !== '') {
    return {
      groups: diff.by_project.filter((g) => g.key.toLowerCase().includes(project)),
      ecosystems: false,
    }
  }
  return {
    groups: diff.by_ecosystem.filter((g) => form.ecosystem === '' || g.key === form.ecosystem),
    ecosystems: true,
  }
}

export function spaceTitle(rules: readonly { name: string; bytes: number }[]): string {
  const total = rules.reduce((sum, r) => sum + r.bytes, 0)
  const top = rules[0]
  if (top === undefined) {
    return 'No cleanable space in the last scan'
  }
  return `${top.name} holds ${PERCENT.format(top.bytes / total)} of the cleanable space`
}

export function changeTitle(bars: readonly Bar[], diff: ScanDiff): string {
  const top = bars.toSorted((a, b) => b.value - a.value)[0]
  const since = diff.previous_at === null ? '' : ` since ${shortDay(diff.previous_at)}`
  if (top === undefined) {
    return `Nothing changed${since}`
  }
  if (top.value < 0) {
    return `Everything shrank${since}, most of all ${bars.toSorted((a, b) => a.value - b.value)[0]?.name}`
  }
  return `${top.name} grew most: ${top.label}${since}`
}

export function freedTitle(data: Analysis): string {
  if (data.freed_bytes === 0) {
    return 'No space freed in this period'
  }
  const total = periodTotal(data.by_day)
  const parts: [string, number][] = [
    ['the Trash', total.trashed_bytes],
    ['clean commands', total.command_bytes],
    ['deletes', total.deleted_bytes],
  ]
  const [method, bytes] = parts.toSorted((a, b) => b[1] - a[1])[0] ?? ['deletes', 0]
  return `${formatBytes(data.freed_bytes)} freed in this period, ${PERCENT.format(bytes / data.freed_bytes)} by ${method}`
}

export function regrowthTitle(rules: readonly RuleRegrowth[]): string {
  const top = rules[0]
  if (top === undefined) {
    return 'No cleaned project filled up again'
  }
  return `${top.key} regrows fastest, ${formatBytes(top.per_day)} a day: clean it on a schedule`
}

export function staleTitle(stale: Analysis['stale']): string {
  if (stale.length === 0) {
    return 'No stale project'
  }
  const bytes = stale.reduce((sum, s) => sum + s.cleanable_bytes, 0)
  return `${formatCount(stale.length)} ${stale.length === 1 ? 'project' : 'projects'} unchanged for 30 days or more ${stale.length === 1 ? 'holds' : 'hold'} ${formatBytes(bytes)}`
}

/** The failures of the rules whose last error has the same reason, and what to do next. */
export interface FailureGroup {
  reason: string
  failures: number
  rules: RuleFailures[]
  next: string
}

function nextStep(reason: string): string {
  const r = reason.toLowerCase()
  if (r.includes('denied') || r.includes('permission')) {
    return 'Give dclean access to the folder, or protect the folder.'
  }
  if (r.includes('busy') || r.includes('in use')) {
    return 'Close the tool that uses the folder, then clean again.'
  }
  if (r.includes('not found') || r.includes('no such')) {
    return 'Scan again: the folder moved or is gone.'
  }
  return 'Open the failed cleanups in History to read each error.'
}

// ponytail: groups by the last error of each rule only; an error column per failure needs `analysis` to group by error.
export function failureGroups(rules: readonly RuleFailures[]): FailureGroup[] {
  const groups = new Map<string, FailureGroup>()
  for (const rule of rules) {
    const reason = rule.last_error ?? 'No message'
    const group = groups.get(reason) ?? { reason, failures: 0, rules: [], next: nextStep(reason) }
    group.failures += rule.failures
    group.rules.push(rule)
    groups.set(reason, group)
  }
  return [...groups.values()].toSorted((a, b) => b.failures - a.failures)
}

/** The best next action: a sentence and a link to the view that does it. */
export interface Action {
  text: string
  label: string
  to: '/cleanup' | '/history'
  search: Record<string, string | boolean>
}

/**
 * The first recommendation of `analysis`, which dclean-app ranks as the best next action. Without
 * one, Cleanup when the scan found build artifacts.
 */
export function bestAction(data: Analysis, artifactBytes: number): Action | null {
  const r = data.recommendations[0]
  switch (r?.kind) {
    case 'stale': {
      return {
        text: `Clean the stale project ${r.subject}: ${formatBytes(r.bytes)}, unchanged for ${formatCount(r.count)} days.`,
        label: 'Review the stale project',
        to: '/cleanup',
        search: { project: r.subject },
      }
    }
    case 'regrowing': {
      return {
        text: `${r.subject} holds ${formatBytes(r.bytes)} again after its last clean. Clean it, or clean it on a schedule.`,
        label: 'Review the project',
        to: '/cleanup',
        search: { project: r.subject },
      }
    }
    case 'failing': {
      return {
        text: `Check the rule ${r.subject}: ${formatCount(r.count)} cleanups failed.`,
        label: 'Show the failed cleanups',
        to: '/history',
        search: { q: r.subject, failed: true },
      }
    }
    case undefined: {
      break
    }
  }
  if (artifactBytes === 0) {
    return null
  }
  return {
    text: `The last scan found ${formatBytes(artifactBytes)} of build artifacts in this scope.`,
    label: 'Review cleanup',
    to: '/cleanup',
    search: {},
  }
}

/** The change of the build artifacts since the previous scan, in the scope of `form`. */
export function grew(
  diff: ScanDiff | undefined,
  form: AnalysisForm,
): { value: string; note: string } {
  if (diff === undefined) {
    return { value: '…', note: 'Reading the scans.' }
  }
  if (diff.cleanable === null) {
    return { value: 'not yet', note: diff.reason ?? 'Scan again later to compare.' }
  }
  const scoped = form.ecosystem !== '' || form.project.trim() !== ''
  const { groups, ecosystems } = diffInScope(diff, form)
  const change = scoped ? groups.reduce((sum, g) => sum + g.delta.change, 0) : diff.cleanable.change
  const top = groups
    .filter((g) => g.delta.change > 0)
    .toSorted((a, b) => b.delta.change - a.delta.change)[0]
  const name = top === undefined || !ecosystems ? top?.key : ecoName(top.key)
  const most = top === undefined ? 'nothing grew' : `${name} grew most, ${signed(top.delta.change)}`
  const rule = form.ruleId === '' ? '' : ' The rule filter does not apply to the scans.'
  return {
    value: signed(change),
    note: `${signed(change)} of build artifacts since the scan of ${diff.previous_at?.slice(0, 10)}: ${most}.${rule}`,
  }
}
