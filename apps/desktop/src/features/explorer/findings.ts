import type { Candidate, Safety, TreeEntry } from '@dclean/api'

import { bulkSelectable, xcodeRefusal } from '@/features/cleanup/grouping'

import type { EntryLink } from './entry-link'

/** An entry of the Explorer with its path, the candidates at or under it, and its section link. */
export interface EntryInfo {
  entry: TreeEntry
  path: string
  findings: Candidate[]
  link: EntryLink | null
}

/** The candidates at `path` or under it. */
export function findingsUnder(path: string, candidates: readonly Candidate[]): Candidate[] {
  const prefix = `${path}/`
  return candidates.filter(
    (candidate) => candidate.path === path || candidate.path.startsWith(prefix),
  )
}

const LEVELS: readonly Safety[] = ['safe', 'caution', 'dangerous']

/** The least safe level of `findings`. */
export function worstSafety(findings: readonly Candidate[]): Safety {
  return LEVELS[Math.max(0, ...findings.map((c) => LEVELS.indexOf(c.safety)))] ?? 'safe'
}

/** The rule names of `findings`, each once. */
export function ruleNames(findings: readonly Candidate[]): string[] {
  return [...new Set(findings.map((candidate) => candidate.rule_name))]
}

/**
 * The candidates that an action on the entry cleans: the entry itself when it is a candidate and
 * Xcode does not refuse it, or else the candidates under it that a bulk selection of Cleanup takes.
 */
export function actionable({ path, findings }: EntryInfo): Candidate[] {
  const own = findings.find((candidate) => candidate.path === path)
  if (own !== undefined) {
    return xcodeRefusal(own) === null ? [own] : []
  }
  return findings.filter((candidate) => bulkSelectable(candidate))
}

/** Whether a bulk selection can take a finding of the entry. */
export function selectable(info: EntryInfo): boolean {
  return info.findings.some((candidate) => bulkSelectable(candidate))
}

/** The candidates that a selection of entries cleans together: each bulk selectable one, once. */
export function selectedFindings(infos: readonly EntryInfo[]): Candidate[] {
  const byPath = new Map(
    infos.flatMap((info) =>
      info.findings.filter((c) => bulkSelectable(c)).map((c) => [c.path, c] as const),
    ),
  )
  return [...byPath.values()]
}
