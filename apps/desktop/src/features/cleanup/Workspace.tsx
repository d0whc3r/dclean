import type { Candidate } from '@dclean/api'
import { type ReactNode, useCallback, useState } from 'react'

import { CandidateTable } from './CandidateTable'
import { useCleanItems, useExclude } from './clean-actions'
import { CleanupFilters } from './CleanupFilters'
import { NoCurrent } from './CleanupStates'
import { DeleteDialog } from './DeleteDialog'
import { Inspector } from './Inspector'
import { SelectionBar } from './SelectionBar'
import { useCandidateTable } from './use-candidate-table'

interface WorkspaceProps {
  candidates: Candidate[]
  linked: string | null
  /** A notice between the filters and the list, such as a scan error. */
  notice: ReactNode
  onClearFilters: () => void
}

/** The filters, the list, the inspector of the current row, the selection bar, and the delete confirmation. */
export function Workspace({ candidates, linked, notice, onClearFilters }: WorkspaceProps) {
  // The table changes in place, so React Compiler memoization would keep stale rows.
  'use no memo'
  const [current, setCurrent] = useState<string | null>(linked)
  const [deleting, setDeleting] = useState<Candidate[]>([])
  const onCurrent = useCallback((path: string) => setCurrent(path), [])
  const model = useCandidateTable(candidates, onCurrent)
  const { table } = model
  const { cleanItems, queueing } = useCleanItems()
  const exclude = useExclude()

  const rows = table.getRowModel().rows
  const item = candidates.find((candidate) => candidate.path === current) ?? rows[0]?.original
  const picked = table.getSelectedRowModel().rows.map((row) => row.original)
  const busy = queueing || exclude.isPending

  return (
    <>
      <CleanupFilters model={model} />
      {notice}
      <div className="grid grid-cols-[minmax(0,1fr)_22rem] items-start gap-4 max-xl:grid-cols-1">
        <CandidateTable
          model={model}
          current={item?.path ?? null}
          found={candidates.length > 0}
          onClearFilters={onClearFilters}
        />
        {item === undefined ? (
          <NoCurrent />
        ) : (
          <Inspector
            candidate={item}
            busy={busy}
            onTrash={() => cleanItems([item], 'trash')}
            onRun={() => cleanItems([item], 'command')}
            onIgnore={() => exclude.mutate({ path: item.path, kind: 'ignore' })}
            onProtect={(project) => exclude.mutate({ path: project, kind: 'protect' })}
            onDelete={() => setDeleting([item])}
          />
        )}
      </div>
      {picked.length > 0 && (
        <SelectionBar
          items={picked}
          busy={busy}
          onClear={() => table.resetRowSelection(true)}
          onDelete={() => setDeleting(picked)}
          onTrash={() => cleanItems(picked, 'trash')}
        />
      )}
      <DeleteDialog
        open={deleting.length > 0}
        items={deleting}
        onClose={() => setDeleting([])}
        onTrash={() => cleanItems(deleting, 'trash')}
        onDelete={() => cleanItems(deleting, 'delete')}
      />
    </>
  )
}
