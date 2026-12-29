import type { Worktree, WorktreeState } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Checkbox } from '@dclean/ui/components/checkbox'
import { SafetyBadge, type Safety } from '@dclean/ui/patterns/safety'
import { FolderTree } from 'lucide-react'

import { ShortPath } from '@/components/data'
import type { DataColumn } from '@/components/data-table/features'
import { formatBytes } from '@/lib/format'
import { sortBySafety } from '@/lib/safety'

import { commonPathPrefix } from './grouping'

/**
 * What a removal of a worktree in each state risks: nothing when its work is in the default
 * branch, work that a remote or a pull request still holds, or work that only this folder has.
 */
const STATE_SAFETY: Record<WorktreeState, Safety> = {
  integrated: 'safe',
  pr_merged: 'safe',
  pr_open: 'caution',
  pr_closed: 'caution',
  pushed: 'caution',
  locked: 'caution',
  blocked: 'caution',
  unknown: 'caution',
  not_pushed: 'dangerous',
  dirty: 'dangerous',
}

/** The name of each level for a worktree: what its removal asks of the user. */
export const STATE_LABEL: Record<Safety, string> = {
  safe: 'Can go',
  caution: 'Check first',
  dangerous: 'Local work',
}

const NOT_FINISHED = 'Only an integrated or merged worktree can be removed'

/** The state and the evidence behind it. */
function stateCell(worktree: Worktree) {
  return (
    <span className="grid min-w-0 justify-items-start gap-0.5">
      <SafetyBadge safety={STATE_SAFETY[worktree.state]}>{worktree.label}</SafetyBadge>
      <span className="max-w-full truncate text-xs text-muted-foreground" title={worktree.evidence}>
        {worktree.evidence}
      </span>
    </span>
  )
}

/** The branch, or the commit of a detached HEAD. */
function branchCell(worktree: Worktree) {
  if (worktree.branch == null) {
    return (
      <span className="font-mono text-muted-foreground" title={worktree.head}>
        detached at {worktree.head.slice(0, 7)}
      </span>
    )
  }
  return (
    <span className="block truncate font-mono" title={worktree.branch}>
      {worktree.branch}
    </span>
  )
}

/** Action column: opens the worktree folder in Explorer. */
function actionsColumn(onExplore: (path: string) => void): DataColumn<Worktree> {
  return {
    id: 'actions',
    meta: { label: 'Actions', className: 'flex justify-end pe-4' },
    size: 48,
    enableResizing: false,
    enableHiding: false,
    cell: ({ row }) => (
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={`Open ${row.original.path} in Explorer`}
        title="Open in Explorer"
        onClick={() => onExplore(row.original.path)}
      >
        <FolderTree aria-hidden="true" />
      </Button>
    ),
  }
}

/** The columns of the worktree table; the paths drop the folder that every path shares. */
export function worktreeColumns(
  rows: readonly Worktree[],
  onExplore: (path: string) => void,
): DataColumn<Worktree>[] {
  const sharedPrefix = commonPathPrefix(rows.flatMap((w) => [w.path, w.repo]))
  return [
    {
      id: 'select',
      meta: { label: 'Select', className: 'ps-4 pe-0' },
      size: 40,
      enableResizing: false,
      enableHiding: false,
      header: ({ table }) => (
        <Checkbox
          aria-label="Select all finished worktrees shown"
          // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
          checked={table.getIsAllPageRowsSelected()}
          indeterminate={table.getIsSomePageRowsSelected() && !table.getIsAllPageRowsSelected()}
          onCheckedChange={(on) => table.toggleAllPageRowsSelected(on)}
        />
      ),
      cell: ({ row }) => (
        <Checkbox
          aria-label={`Select ${row.original.path}`}
          // oxlint-disable-next-line react/checked-requires-onchange-or-readonly -- Base UI takes onCheckedChange
          checked={row.getIsSelected()}
          disabled={!row.getCanSelect()}
          title={row.getCanSelect() ? undefined : NOT_FINISHED}
          onCheckedChange={(on) => row.toggleSelected(on)}
        />
      ),
    },
    {
      id: 'size',
      header: 'Disk',
      meta: { label: 'Disk', className: 'flex justify-end' },
      size: 96,
      minSize: 80,
      maxSize: 200,
      accessorFn: (row) => row.size,
      sortFn: 'basic',
      sortDescFirst: true,
      // A group header sorts by the size of its worktrees together.
      aggregationFn: 'sum',
      cell: ({ row }) => <span className="measured">{formatBytes(row.original.size)}</span>,
    },
    {
      id: 'state',
      header: 'State',
      meta: { label: 'State' },
      size: 248,
      minSize: 160,
      maxSize: 480,
      accessorFn: (row) => STATE_SAFETY[row.state],
      sortFn: sortBySafety,
      // The value is the list of levels shown.
      filterFn: (row, _id, value) =>
        Array.isArray(value) && value.includes(STATE_SAFETY[row.original.state]),
      cell: ({ row }) => stateCell(row.original),
    },
    {
      id: 'path',
      header: 'Worktree',
      meta: { label: 'Worktree', grow: true },
      size: 240,
      enableResizing: false,
      enableHiding: false,
      enableGlobalFilter: true,
      accessorFn: (row) => row.path,
      sortFn: 'text',
      cell: ({ row }) => <ShortPath path={row.original.path} prefix={sharedPrefix} focusable />,
    },
    {
      id: 'branch',
      header: 'Branch',
      meta: { label: 'Branch', priority: 1 },
      size: 220,
      minSize: 120,
      maxSize: 480,
      enableGlobalFilter: true,
      accessorFn: (row) => row.branch ?? '',
      sortFn: 'text',
      cell: ({ row }) => branchCell(row.original),
    },
    {
      id: 'repo',
      header: 'Repository',
      meta: { label: 'Repository', priority: 2 },
      size: 200,
      minSize: 120,
      maxSize: 480,
      enableGlobalFilter: true,
      accessorFn: (row) => row.repo,
      sortFn: 'text',
      filterFn: (row, _id, value) => row.original.repo === value,
      cell: ({ row }) => <ShortPath path={row.original.repo} prefix={sharedPrefix} />,
    },
    actionsColumn(onExplore),
  ]
}
