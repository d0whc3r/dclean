import type { Candidate } from '@dclean/api'
import { useQuery } from '@tanstack/react-query'
import { useCallback, useMemo, useRef, useState } from 'react'

import { useFillHeight } from '@/components/data-table/fill-height'
import { analysisQuery } from '@/features/analysis/queries'
import { useWidthStep } from '@/lib/width-step'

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
  const panels = useRef<HTMLDivElement>(null)
  useFillHeight(useCallback(() => panels.current, []))
  const [current, setCurrent] = useState<string | null>(linked)
  const [deleting, setDeleting] = useState<Candidate[]>([])
  const [groupBy, setGroupBy] = useState<GroupBy>('flat')
  const [collapsed, setCollapsed] = useState<Set<string>>(() => new Set())
  const [inspectorOpen, setInspectorOpen] = useState(true)
  // Below the wide step the inspector is a drawer, which a click on a row opens.
  const wide = useWidthStep() === 'wide'
  const [drawerOpen, setDrawerOpen] = useState(linked !== null && !wide)

  const onCurrent = useCallback(
    (path: string) => {
      setCurrent(path)
      setDrawerOpen(!wide)
    },
    [wide],
  )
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
  const { table, kept } = model
  const listed = table.getRowModel().rows.map((row) => row.original)
  const live = (item: Candidate) => !kept.gone.has(item.path)
  const visible = listed.filter((candidate) => live(candidate))
  const visiblePrefix = commonPathPrefix(listed.map((candidate) => candidate.path))
  const groups = groupBy === 'flat' ? [] : buildGroups(listed, groupBy, kept)
  const allCollapsed = groups.length > 0 && groups.every((group) => collapsed.has(group.key))
  const staleCount = visible.filter(
    (candidate) =>
      candidate.project != null &&
      (staleProjects.get(candidate.project) ?? 0) >= STALE_DAYS_THRESHOLD,
  ).length

  // The inspector never moves on to another item by itself, so its buttons keep their target.
  const shown = current !== null && kept.first.has(current) ? current : listed[0]?.path
  const item =
    candidates.find((candidate) => candidate.path === current) ??
    candidates.find((candidate) => candidate.path === shown)
  const selected = table.getSelectedRowModel().rows.map((row) => row.original)
  const picked = selected.filter((candidate) => live(candidate))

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
    panels,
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
    // The toggle is only at the wide step; below it the drawer always has the inspector.
    inspectorShown: inspectorOpen || !wide,
    drawerOpen,
    onCloseDrawer: () => setDrawerOpen(false),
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
