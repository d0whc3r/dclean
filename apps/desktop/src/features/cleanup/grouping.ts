import type { Candidate, GroupSource } from '@dclean/api'
import type { Safety } from '@dclean/ui/patterns/safety'
import type { RowSelectionState } from '@tanstack/react-table'

import type { KeptRows } from '@/components/data-table/kept-rows'
import { ecoName } from '@/lib/ecosystems'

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
  return !candidate.report_only && (candidate.guard == null || candidate.guard.kind === 'clear')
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

/** The candidates of one checkout (main or linked worktree) of a Git project group. */
export interface CheckoutGroup {
  path: string
  items: Candidate[]
  /** The items that are still there; `totalSize` counts only them. */
  live: Candidate[]
  totalSize: number
}

export interface CandidateGroup {
  key: string
  label: string
  /** Full directory path for project groups, or ecosystem label for rule groups. */
  subtitle: string | null
  ecosystem: string | null
  /** For a project group, what decides it, and why it has no Git identity. */
  source: GroupSource | null
  reason: string | null
  items: Candidate[]
  /** The items that are still there; the selection, the size, and the counts take only them. */
  live: Candidate[]
  totalSize: number
  safetyCounts: Record<Safety, number>
  /** For a project group with Git, each checkout in the order found. */
  checkouts: CheckoutGroup[]
}

export type GroupedRow =
  | { kind: 'group'; group: CandidateGroup }
  | { kind: 'checkout'; checkout: CheckoutGroup; groupKey: string }
  | { kind: 'candidate'; candidate: Candidate; groupKey: string }

export type GroupCheckState = 'checked' | 'indeterminate' | 'unchecked'

type GroupMeta = Pick<
  CandidateGroup,
  'key' | 'label' | 'subtitle' | 'ecosystem' | 'source' | 'reason'
>

function groupMeta(candidate: Candidate, mode: Exclude<GroupBy, 'flat'>): GroupMeta {
  switch (mode) {
    case 'project': {
      const { key, name, source, reason } = candidate.group
      return {
        key: `project:${key}`,
        label: name || key,
        subtitle: key,
        ecosystem: null,
        source,
        reason: reason ?? null,
      }
    }
    case 'ecosystem':
      return {
        key: `ecosystem:${candidate.ecosystem}`,
        label: ecoName(candidate.ecosystem),
        subtitle: null,
        ecosystem: candidate.ecosystem,
        source: null,
        reason: null,
      }
    case 'rule':
      return {
        key: `rule:${candidate.rule_id}`,
        label: candidate.rule_name,
        subtitle: ecoName(candidate.ecosystem),
        ecosystem: candidate.ecosystem,
        source: null,
        reason: null,
      }
  }
}

const NOTHING_KEPT: Pick<KeptRows<Candidate>, 'gone' | 'first'> = {
  gone: new Set(),
  first: new Map(),
}

/**
 * Groups `candidates` by `mode`, preserving the candidate order inside each group and sorting
 * groups by aggregate size descending. A gone candidate of `kept` keeps its row, and the groups
 * keep the order of the sizes that the user first saw.
 */
export function buildGroups(
  candidates: readonly Candidate[],
  mode: Exclude<GroupBy, 'flat'>,
  kept: Pick<KeptRows<Candidate>, 'gone' | 'first'> = NOTHING_KEPT,
): CandidateGroup[] {
  const map = new Map<string, CandidateGroup>()
  const firstSize = new Map<string, number>()
  for (const candidate of candidates) {
    const meta = groupMeta(candidate, mode)
    let group = map.get(meta.key)
    if (group === undefined) {
      group = {
        ...meta,
        items: [],
        live: [],
        totalSize: 0,
        safetyCounts: { safe: 0, caution: 0, dangerous: 0 },
        checkouts: [],
      }
      map.set(meta.key, group)
    }
    group.items.push(candidate)
    firstSize.set(
      meta.key,
      (firstSize.get(meta.key) ?? 0) + (kept.first.get(candidate.path) ?? candidate).size,
    )
    const gone = kept.gone.has(candidate.path)
    if (!gone) {
      group.live.push(candidate)
      group.totalSize += candidate.size
      group.safetyCounts[candidate.safety] += 1
    }
    const path = mode === 'project' ? candidate.group.checkout : null
    if (path != null) {
      let checkout = group.checkouts.find((c) => c.path === path)
      if (checkout === undefined) {
        checkout = { path, items: [], live: [], totalSize: 0 }
        group.checkouts.push(checkout)
      }
      checkout.items.push(candidate)
      if (!gone) {
        checkout.live.push(candidate)
        checkout.totalSize += candidate.size
      }
    }
  }
  return [...map.values()].toSorted(
    (a, b) =>
      (firstSize.get(b.key) ?? 0) - (firstSize.get(a.key) ?? 0) || a.label.localeCompare(b.label),
  )
}

/**
 * Flattens groups and their expanded candidates into a single virtualizable list. A group with
 * checkouts lists each checkout, then its candidates.
 */
export function flattenGroups(
  groups: readonly CandidateGroup[],
  collapsed: ReadonlySet<string>,
): GroupedRow[] {
  const rows: GroupedRow[] = []
  const items = (list: readonly Candidate[], groupKey: string) => {
    for (const candidate of list) {
      rows.push({ kind: 'candidate', candidate, groupKey })
    }
  }
  for (const group of groups) {
    rows.push({ kind: 'group', group })
    if (collapsed.has(group.key)) {
      continue
    }
    for (const checkout of group.checkouts) {
      rows.push({ kind: 'checkout', checkout, groupKey: group.key })
      items(checkout.items, group.key)
    }
    // The items outside any checkout, as the CLI lists them after the checkouts.
    const loose = group.items.filter(
      (c) => c.group.checkout === null || group.checkouts.length === 0,
    )
    items(loose, group.key)
  }
  return rows
}

/** Returns whether all, some, or none of the bulk-selectable items of `group` are selected. */
export function groupCheckState(
  group: CandidateGroup,
  selection: Readonly<RowSelectionState>,
): GroupCheckState {
  const items = group.live.filter((item) => bulkSelectable(item))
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
  for (const item of group.live.filter((candidate) => bulkSelectable(candidate))) {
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
              item.project != null &&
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
  if (candidate.project == null) {
    return null
  }
  return staleProjects.get(candidate.project) ?? null
}
