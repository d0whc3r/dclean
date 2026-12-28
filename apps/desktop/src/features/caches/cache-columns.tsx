import type { Candidate } from '@dclean/api'
import { SafetyBadge } from '@dclean/ui/patterns/safety'

import { ShortPath, RuleCell } from '@/components/data'
import type { DataColumn } from '@/components/data-table/features'
import { RowJobCell } from '@/components/JobStatus'
import { sortBySafety } from '@/lib/safety'

import { CacheAction } from './CacheAction'
import { CacheDetails, CacheSize } from './ContainerEngines'
import { engineOf } from './engine'

/**
 * How a cache without a clean command is cleaned: by hand with the command of its tool, nothing
 * for another report-only match or an engine, else a move to the Trash.
 */
function cleanWith(cache: Candidate): string {
  if (cache.manual_cmd != null) {
    return `By hand: ${cache.manual_cmd}`
  }
  if (cache.report_only) {
    return 'Nothing: report only'
  }
  return engineOf(cache) === null ? 'Move to Trash' : 'Nothing'
}

export interface CacheActions {
  busy: boolean
  onTrash: (path: string) => void
  onRun: (path: string) => void
  /** Opens the folder of a cache in the Explorer. */
  onExplore: (path: string) => void
  /** Opens the removal of the items of a cache. */
  onRemoveItems: (cache: Candidate) => void
}

export function cacheColumns(actions: CacheActions): DataColumn<Candidate>[] {
  return [
    {
      id: 'cache',
      header: 'Cache',
      meta: { label: 'Cache', className: 'overflow-hidden' },
      size: 200,
      minSize: 120,
      maxSize: 400,
      accessorFn: (cache) => cache.rule_name,
      sortFn: 'text',
      enableGlobalFilter: true,
      cell: ({ row }) => (
        <>
          <RuleCell ecosystem={row.original.ecosystem}>{row.original.rule_name}</RuleCell>
          <CacheDetails cache={row.original} />
        </>
      ),
    },
    {
      id: 'size',
      header: 'Size',
      meta: { label: 'Size', className: 'flex justify-end measured' },
      size: 96,
      minSize: 80,
      maxSize: 200,
      accessorFn: (cache) => cache.size,
      sortFn: 'basic',
      sortDescFirst: true,
      cell: ({ row }) => <CacheSize cache={row.original} />,
    },
    {
      id: 'safety',
      header: 'Safety',
      meta: { label: 'Safety', priority: 2 },
      size: 112,
      minSize: 96,
      maxSize: 200,
      accessorFn: (cache) => cache.safety,
      sortFn: sortBySafety,
      cell: ({ row }) => <SafetyBadge safety={row.original.safety} />,
    },
    {
      id: 'path',
      header: 'Path',
      meta: { label: 'Path', priority: 1, grow: true },
      size: 160,
      enableResizing: false,
      accessorFn: (cache) => cache.path,
      sortFn: 'text',
      enableGlobalFilter: true,
      cell: ({ row }) => <ShortPath path={row.original.path} />,
    },
    {
      id: 'clean',
      header: 'Clean with',
      meta: { label: 'Clean with', priority: 3 },
      size: 160,
      minSize: 96,
      maxSize: 400,
      accessorFn: (cache) => cache.clean_cmd ?? '',
      sortFn: 'text',
      enableGlobalFilter: true,
      cell: ({ row }) =>
        row.original.clean_cmd == null ? (
          <span className="wrap-anywhere text-muted-foreground">{cleanWith(row.original)}</span>
        ) : (
          <span className="measured wrap-anywhere">{row.original.clean_cmd}</span>
        ),
    },
    {
      id: 'job',
      header: 'Status',
      // A job is rare and short-lived, so this column hides first.
      meta: { label: 'Status', priority: 4, floats: true },
      size: 176,
      minSize: 96,
      maxSize: 400,
      enableSorting: false,
      cell: ({ row }) => <RowJobCell path={row.original.path} />,
    },
    {
      id: 'action',
      header: () => <span className="sr-only">Action</span>,
      meta: { label: 'Action', className: 'flex justify-end' },
      // The widest action: "Remove one…" and the menu button.
      size: 208,
      enableResizing: false,
      enableHiding: false,
      enableSorting: false,
      cell: ({ row }) => <CacheAction cache={row.original} {...actions} />,
    },
  ]
}
