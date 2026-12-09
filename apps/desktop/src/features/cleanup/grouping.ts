import type { Candidate } from '@dclean/api'
import type { Safety } from '@dclean/ui/patterns/safety'
import type { RowSelectionState } from '@tanstack/react-table'

import { ecoName } from '@/lib/ecosystems'
import { splitPath } from '@/lib/format'

export type GroupBy = 'flat' | 'project' | 'ecosystem' | 'rule'

export const GROUP_OPTIONS: readonly { value: GroupBy; label: string }[] = [
  { value: 'flat', label: 'Flat list' },
  { value: 'project', label: 'Group by project' },
  { value: 'ecosystem', label: 'Group by ecosystem' },
  { value: 'rule', label: 'Group by rule' },
]

export const STALE_DAYS_THRESHOLD = 30

export type SelectionPreset = 'safe' | 'stale' | 'visible' | 'invert' | 'clear'

/** Why the checkbox of a guarded candidate is off; the inspector shows the evidence. */
export const GUARDED_TITLE = 'dclean does not select it: open the details to see why'

/**
 * False when Git tracks files in the candidate, a tool uses it, its check could not run, or it is
 * an Xcode DeviceSupport version or archive.
 */
export function bulkSelectable(candidate: Candidate): boolean {
  return !candidate.report_only && (candidate.guard === null || candidate.guard.kind === 'clear')
}

/** Why dclean offers no cleanup of a match that its rule only reports. */
export const REPORT_ONLY = 'Report only: dclean shows this folder and its size but never cleans it'

/** Why dclean refuses to clean an Xcode archive or a kept DeviceSupport version; null otherwise. */
export function xcodeRefusal(candidate: Candidate): string | null {
  const guard = candidate.guard
  if (guard?.kind === 'archive') {
    return 'An Xcode archive holds the dSYMs of a shipped build: dclean only lists it'
  }
  if (guard?.kind !== 'device_support') {
    return null
  }
  if (guard.version === null) {
    return `dclean cannot read the ${guard.family} version: it only reports this folder`
  }
  return guard.newest ? `dclean keeps the newest ${guard.family} DeviceSupport version` : null
}

export interface CandidateGroup {
  key: string
  label: string
  /** Full directory path for project groups, or ecosystem label for rule groups. */
  subtitle: string | null
  ecosystem: string | null
  items: Candidate[]
  totalSize: number
  safetyCounts: Record<Safety, number>
}

export type GroupedRow =
  | { kind: 'group'; group: CandidateGroup }
  | { kind: 'candidate'; candidate: Candidate; groupKey: string }

export type GroupCheckState = 'checked' | 'indeterminate' | 'unchecked'

function parentDir(path: string): string {
  const dir = splitPath(path).dir
  return dir.length > 1 && dir.endsWith('/') ? dir.slice(0, -1) : dir || '/'
}

function groupMeta(
  candidate: Candidate,
  mode: Exclude<GroupBy, 'flat'>,
): { key: string; label: string; subtitle: string | null; ecosystem: string | null } {
  switch (mode) {
    case 'project': {
      const dir = candidate.project ?? parentDir(candidate.path)
      const label = splitPath(dir).name || dir
      return { key: `project:${dir}`, label, subtitle: dir, ecosystem: null }
    }
    case 'ecosystem':
      return {
        key: `ecosystem:${candidate.ecosystem}`,
        label: ecoName(candidate.ecosystem),
        subtitle: null,
        ecosystem: candidate.ecosystem,
      }
    case 'rule':
      return {
        key: `rule:${candidate.rule_id}`,
        label: candidate.rule_name,
        subtitle: ecoName(candidate.ecosystem),
        ecosystem: candidate.ecosystem,
      }
  }
}

/**
 * Groups `candidates` by `mode`, preserving the candidate order inside each group and sorting
 * groups by aggregate size descending.
 */
export function buildGroups(
  candidates: readonly Candidate[],
  mode: Exclude<GroupBy, 'flat'>,
): CandidateGroup[] {
  const map = new Map<string, CandidateGroup>()
  for (const candidate of candidates) {
    const meta = groupMeta(candidate, mode)
    let group = map.get(meta.key)
    if (group === undefined) {
      group = {
        ...meta,
        items: [],
        totalSize: 0,
        safetyCounts: { safe: 0, caution: 0, dangerous: 0 },
      }
      map.set(meta.key, group)
    }
    group.items.push(candidate)
    group.totalSize += candidate.size
    group.safetyCounts[candidate.safety] += 1
  }
  return [...map.values()].toSorted(
    (a, b) => b.totalSize - a.totalSize || a.label.localeCompare(b.label),
  )
}

/** Flattens groups and their expanded candidates into a single virtualizable list. */
export function flattenGroups(
  groups: readonly CandidateGroup[],
  collapsed: ReadonlySet<string>,
): GroupedRow[] {
  const rows: GroupedRow[] = []
  for (const group of groups) {
    rows.push({ kind: 'group', group })
    if (!collapsed.has(group.key)) {
      for (const candidate of group.items) {
        rows.push({ kind: 'candidate', candidate, groupKey: group.key })
      }
    }
  }
  return rows
}

/** Returns whether all, some, or none of the bulk-selectable items of `group` are selected. */
export function groupCheckState(
  group: CandidateGroup,
  selection: Readonly<RowSelectionState>,
): GroupCheckState {
  const items = group.items.filter((item) => bulkSelectable(item))
  const selected = items.filter((item) => Object.hasOwn(selection, item.path)).length
  if (selected === 0) {
    return 'unchecked'
  }
  return selected === items.length ? 'checked' : 'indeterminate'
}

/** Toggles the bulk-selectable candidates of `group`: deselects them if all are checked, else selects them. */
export function toggleGroupSelection(
  group: CandidateGroup,
  selection: Readonly<RowSelectionState>,
): RowSelectionState {
  const next: RowSelectionState = { ...selection }
  const deselectAll = groupCheckState(group, selection) === 'checked'
  for (const item of group.items.filter((candidate) => bulkSelectable(candidate))) {
    if (deselectAll) {
      delete next[item.path]
    } else {
      next[item.path] = true
    }
  }
  return next
}

/**
 * Longest common directory prefix shared by two or more paths, ending with `/`.
 * Returns `''` when there are fewer than two paths or they only share `/`.
 */
export function commonPathPrefix(paths: readonly string[]): string {
  if (paths.length < 2) {
    return ''
  }
  const split = paths.map((path) => path.split('/'))
  const shortest = Math.min(...split.map((parts) => parts.length))
  const shared: string[] = []
  for (let i = 0; i < shortest - 1; i += 1) {
    const segment = split[0]?.[i]
    if (segment !== undefined && split.every((parts) => parts[i] === segment)) {
      shared.push(segment)
    } else {
      break
    }
  }
  if (shared.length <= 1 && shared[0] === '') {
    return ''
  }
  return `${shared.join('/')}/`
}

/** Computes the next row selection for a quick selection preset over the bulk-selectable `visible` candidates. */
export function applySelectionPreset(
  preset: SelectionPreset,
  visible: readonly Candidate[],
  current: Readonly<RowSelectionState>,
  staleProjects: ReadonlyMap<string, number>,
): RowSelectionState {
  const selectable = visible.filter((item) => bulkSelectable(item))
  switch (preset) {
    case 'clear':
      return {}
    case 'visible':
      return Object.fromEntries(selectable.map((item) => [item.path, true as const]))
    case 'safe':
      return Object.fromEntries(
        selectable
          .filter((item) => item.safety === 'safe')
          .map((item) => [item.path, true as const]),
      )
    case 'stale':
      return Object.fromEntries(
        selectable
          .filter(
            (item) =>
              item.project !== null &&
              (staleProjects.get(item.project) ?? 0) >= STALE_DAYS_THRESHOLD,
          )
          .map((item) => [item.path, true as const]),
      )
    case 'invert': {
      const next: RowSelectionState = {}
      for (const item of selectable) {
        if (!Object.hasOwn(current, item.path)) {
          next[item.path] = true
        }
      }
      return next
    }
  }
}

/** Returns the stale days for a candidate if its project is reported stale, else null. */
export function staleDaysFor(
  candidate: Candidate,
  staleProjects: ReadonlyMap<string, number>,
): number | null {
  if (candidate.project === null) {
    return null
  }
  return staleProjects.get(candidate.project) ?? null
}
