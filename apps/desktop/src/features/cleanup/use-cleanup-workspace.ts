import type { Candidate } from '@dclean/api'
import { useQuery } from '@tanstack/react-query'
import { useCallback, useMemo, useState } from 'react'

import { analysisQuery } from '@/features/analysis/queries'

import {
  applySelectionPreset,
  buildGroups,
  commonPathPrefix,
  type GroupBy,
  type SelectionPreset,
  STALE_DAYS_THRESHOLD,
} from './grouping'
import { useCandidateTable } from './use-candidate-table'
import { setRowSelection, useCleanupView } from './view'

/** State and derived grouping/selection data for the Cleanup workspace. */
export function useCleanupWorkspace(candidates: Candidate[], linked: string | null) {
  'use no memo'
  const [current, setCurrent] = useState<string | null>(linked)
  const [deleting, setDeleting] = useState<Candidate[]>([])
  const [groupBy, setGroupBy] = useState<GroupBy>('flat')
  const [collapsed, setCollapsed] = useState<Set<string>>(() => new Set())
  const [inspectorOpen, setInspectorOpen] = useState(true)

  const onCurrent = useCallback((path: string) => setCurrent(path), [])
  const { rowSelection } = useCleanupView()

  const analysis = useQuery({ ...analysisQuery({}), throwOnError: false }).data
  const staleProjects = useMemo(() => {
    const map = new Map<string, number>()
    for (const entry of analysis?.stale ?? []) {
      map.set(entry.project, entry.days_unchanged)
    }
    return map
  }, [analysis])

  const sharedPrefix = useMemo(
    () => commonPathPrefix(candidates.map((candidate) => candidate.path)),
    [candidates],
  )

  const model = useCandidateTable(candidates, onCurrent, sharedPrefix, staleProjects)
  const { table } = model
  const rows = table.getRowModel().rows
  const visible = rows.map((row) => row.original)
  const visiblePrefix = commonPathPrefix(visible.map((candidate) => candidate.path))
  const groups = groupBy === 'flat' ? [] : buildGroups(visible, groupBy)
  const allCollapsed = groups.length > 0 && groups.every((group) => collapsed.has(group.key))
  const staleCount = visible.filter(
    (candidate) =>
      candidate.project !== null &&
      (staleProjects.get(candidate.project) ?? 0) >= STALE_DAYS_THRESHOLD,
  ).length

  const item = candidates.find((candidate) => candidate.path === current) ?? rows[0]?.original
  const picked = table.getSelectedRowModel().rows.map((row) => row.original)

  function onGroupByChange(next: GroupBy) {
    setGroupBy(next)
    setCollapsed(new Set())
  }

  function onToggleGroup(key: string) {
    setCollapsed((prev) => {
      const next = new Set(prev)
      if (next.has(key)) {
        next.delete(key)
      } else {
        next.add(key)
      }
      return next
    })
  }

  function onPreset(preset: SelectionPreset) {
    setRowSelection((prev) => applySelectionPreset(preset, visible, prev, staleProjects))
  }

  return {
    model,
    table,
    item,
    picked,
    deleting,
    setDeleting,
    groupBy,
    groups,
    collapsed,
    allCollapsed,
    staleCount,
    staleProjects,
    visiblePrefix,
    rowSelection,
    inspectorOpen,
    onCurrent,
    onGroupByChange,
    onToggleGroup,
    onExpandAll: () => setCollapsed(new Set()),
    onCollapseAll: () => setCollapsed(new Set(groups.map((group) => group.key))),
    onPreset,
    onToggleInspector: () => setInspectorOpen((open) => !open),
    onSelectionChange: setRowSelection,
  }
}
