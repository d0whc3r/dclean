import type { InstalledApp, PartialReason, PlanItem } from '@dclean/api'
import type { RowSelectionState } from '@tanstack/react-table'
import { useState } from 'react'

import { DataTable } from '@/components/data-table/DataTable'
import { useDataTable } from '@/components/data-table/useDataTable'
import { formatBytes, formatCount, sumSizes } from '@/lib/format'

import { canSelect, defaultSelection, partialSentence } from './plan'
import { PLAN_COLUMNS } from './plan-columns'
import { PlanActions } from './PlanActions'

/** The items of a plan, with the high-confidence items that dclean can move selected first. */
export function PlanTable({
  app,
  items,
  command,
  running,
  unreadableDirs,
}: {
  app: InstalledApp
  items: PlanItem[]
  /** The command of the package manager of a packaged app. */
  command: string | null
  /** A process of the app runs now. */
  running: boolean
  /** The leftover folders that dclean cannot list. */
  unreadableDirs: PartialReason[]
}) {
  // The table changes in place, so React Compiler memoization would keep stale rows.
  'use no memo'
  const locked = app.scope === 'system'
  const [rowSelection, setRowSelection] = useState<RowSelectionState>(() =>
    locked ? {} : defaultSelection(items),
  )
  const model = useDataTable({
    id: 'uninstall-plan',
    rows: items,
    columns: PLAN_COLUMNS,
    getRowId: (item) => item.path,
    keepKey: app.id,
    options: {
      enableRowSelection: (row) => !locked && canSelect(row.original),
      state: { rowSelection },
      onRowSelectionChange: setRowSelection,
    },
  })
  const picked = model.table
    .getSelectedRowModel()
    .rows.filter((row) => !model.kept.gone.has(row.id))
    .map((row) => row.original)

  return (
    <>
      <div>
        <p className="font-mono text-2xl leading-none tracking-[-0.03em]">
          {formatBytes(sumSizes(items))}
        </p>
        <p className="mt-2 text-muted-foreground">
          {formatCount(items.length)} {items.length === 1 ? 'item' : 'items'}. A high match carries
          the bundle id or the package name. Check a medium or low match before you pick it.
        </p>
      </div>
      {locked && (
        <p
          role="note"
          className="rounded-lg border border-destructive/40 bg-destructive/10 px-3 py-2"
        >
          {app.name} is protected: it is part of the OS, and dclean never removes it.
        </p>
      )}
      {running && !locked && (
        <p role="alert" className="rounded-lg border bg-muted px-3 py-2">
          {app.name} is running. Quit it before you uninstall it.
        </p>
      )}
      {command !== null && (
        <p className="rounded-lg border bg-muted px-3 py-2">
          dclean does not remove the package. Run{' '}
          <span className="measured text-foreground">{command}</span> to remove it.
        </p>
      )}
      {unreadableDirs.map((dir) => (
        <p key={dir.path} className="text-muted-foreground">
          The plan can miss leftovers: {partialSentence(dir)}
        </p>
      ))}
      <DataTable label={`Uninstall plan of ${app.name}`} model={model} rowHeight={52} />
      <PlanActions app={app} picked={picked} />
    </>
  )
}
