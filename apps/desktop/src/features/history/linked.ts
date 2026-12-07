import type { HistoryEntry } from '@dclean/api'

import type { HistorySearch } from '@/lib/links'

/** The cleanups that a link asks for: of a rule id or under a path, and failed ones only. */
export function linkedEntries(entries: HistoryEntry[], search: HistorySearch): HistoryEntry[] {
  const { q, failed } = search
  const matches = (entry: HistoryEntry) =>
    q === undefined || entry.rule_id === q || entry.path.includes(q)
  return entries.filter((entry) => matches(entry) && (failed !== true || !entry.ok))
}
