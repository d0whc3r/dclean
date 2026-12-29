import type { Candidate } from '@dclean/api'
import type { ReactNode } from 'react'

import { CandidateTable } from './CandidateTable'
import { useCandidateActions } from './clean-actions'
import { CleanupFilters } from './CleanupFilters'
import { NoCurrent } from './CleanupStates'
import { DeleteDialog } from './DeleteDialog'
import { Inspector } from './Inspector'
import { SelectionBar } from './SelectionBar'
import { useCleanupWorkspace } from './use-cleanup-workspace'

interface WorkspaceProps {
  candidates: Candidate[]
  linked: string | null
  /** A notice between the filters and the list, such as a scan error. */
  notice: ReactNode
  onClearFilters: () => void
  onExplore: (path: string) => void
}

/** The filters, the list, the inspector of the current row, the selection bar, and the delete confirmation. */
export function Workspace({
  candidates,
  linked,
  notice,
  onClearFilters,
  onExplore,
}: WorkspaceProps) {
  // The table changes in place, so React Compiler memoization would keep stale rows.
  'use no memo'
  const ws = useCleanupWorkspace(candidates, linked)
  const { item } = ws
  const { busy, cleanItems, cleanPreferCommand, exclude, ignore, protect } = useCandidateActions()

  return (
    <>
      <CleanupFilters
        onClearAll={onClearFilters}
        model={ws.model}
        groupBy={ws.groupBy}
        onGroupByChange={ws.onGroupByChange}
        onExpandAll={ws.onExpandAll}
        onCollapseAll={ws.onCollapseAll}
        hasGroups={ws.groups.length > 0}
        allCollapsed={ws.allCollapsed}
        staleCount={ws.staleCount}
        onPreset={ws.onPreset}
        inspectorOpen={ws.inspectorOpen}
        onToggleInspector={ws.onToggleInspector}
      />
      {notice}
      <div
        ref={ws.panels}
        className={
          ws.inspectorShown
            ? 'grid grid-cols-[minmax(0,1fr)_22rem] items-start gap-4 compact:grid-cols-1'
            : 'grid grid-cols-1 items-start gap-4'
        }
      >
        <CandidateTable
          model={ws.model}
          current={ws.item?.path ?? null}
          found={candidates.length > 0}
          groupBy={ws.groupBy}
          groups={ws.groups}
          collapsed={ws.collapsed}
          selection={ws.rowSelection}
          sharedPrefix={ws.visiblePrefix}
          staleProjects={ws.staleProjects}
          onToggleGroup={ws.onToggleGroup}
          onSelectionChange={ws.onSelectionChange}
          onCurrent={ws.onCurrent}
          onClearFilters={onClearFilters}
        />
        {ws.inspectorShown &&
          (item === undefined ? (
            <NoCurrent />
          ) : (
            <Inspector
              open={ws.drawerOpen}
              onClose={ws.onCloseDrawer}
              candidate={item}
              busy={busy}
              onTrash={() => cleanItems([item], 'trash')}
              onRun={() => cleanItems([item], 'command')}
              onIgnore={() => exclude({ path: item.path, kind: 'ignore' })}
              onProtect={(project) => exclude({ path: project, kind: 'protect' })}
              onExplore={() => onExplore(item.path)}
              onDelete={() => ws.setDeleting([item])}
            />
          ))}
      </div>
      {ws.picked.length > 0 && (
        <SelectionBar
          items={ws.picked}
          busy={busy}
          onClear={() => ws.table.resetRowSelection(true)}
          onDelete={() => ws.setDeleting(ws.picked)}
          onTrash={() => cleanItems(ws.picked, 'trash')}
          onRunCommands={() => cleanItems(ws.picked, 'command')}
          onPreferCommands={() => cleanPreferCommand(ws.picked, 'trash')}
          onIgnore={() => ignore(ws.picked)}
          onProtect={(projects) => protect(ws.picked, projects)}
        />
      )}
      <DeleteDialog
        open={ws.deleting.length > 0}
        items={ws.deleting}
        onClose={() => ws.setDeleting([])}
        onTrash={() => cleanItems(ws.deleting, 'trash')}
        onDelete={() => cleanItems(ws.deleting, 'delete')}
      />
    </>
  )
}
