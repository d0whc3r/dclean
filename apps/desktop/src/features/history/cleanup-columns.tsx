import type { HistoryEntry } from '@dclean/api'
import { SafetyBadge } from '@dclean/ui/patterns/safety'

import { ShortPath } from '@/components/data'
import type { DataColumn } from '@/components/data-table/features'
import { formatBytes } from '@/lib/format'

const METHOD: Record<HistoryEntry['method'], string> = {
  trash: 'Moved to Trash',
  delete: 'Deleted',
  command: 'Ran the clean command',
}

const TIME = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' })

export const COLUMNS: DataColumn<HistoryEntry>[] = [
  {
    id: 'when',
    header: 'When',
    meta: { label: 'When', className: 'text-muted-foreground' },
    size: 176,
    minSize: 128,
    maxSize: 320,
    accessorFn: (entry) => Date.parse(entry.at),
    sortFn: 'basic',
    sortDescFirst: true,
    cell: ({ row }) => TIME.format(new Date(row.original.at)),
  },
  {
    id: 'path',
    header: 'Path',
    meta: { label: 'Path', grow: true },
    size: 160,
    accessorFn: (entry) => entry.path,
    sortFn: 'text',
    enableGlobalFilter: true,
    enableResizing: false,
    cell: ({ row }) => <ShortPath path={row.original.path} focusable />,
  },
  {
    id: 'action',
    header: 'Action',
    meta: { label: 'Action', priority: 1 },
    size: 176,
    minSize: 128,
    maxSize: 320,
    accessorFn: (entry) => METHOD[entry.method],
    sortFn: 'text',
    enableGlobalFilter: true,
    cell: ({ row }) => (
      <span className="grid">
        {row.original.ok ? (
          METHOD[row.original.method]
        ) : (
          <span className="text-destructive">{METHOD[row.original.method]}, failed</span>
        )}
        {row.original.command !== null && (
          <span
            className="truncate font-mono text-xs text-muted-foreground"
            title={row.original.command}
          >
            {row.original.command}
          </span>
        )}
      </span>
    ),
  },
  {
    id: 'safety',
    header: 'Safety',
    meta: { label: 'Safety', priority: 2 },
    size: 112,
    minSize: 96,
    maxSize: 160,
    accessorFn: (entry) => entry.safety,
    sortFn: 'text',
    enableGlobalFilter: true,
    cell: ({ row }) => <SafetyBadge safety={row.original.safety} />,
  },
  {
    id: 'freed',
    header: 'Freed',
    meta: { label: 'Freed', className: 'flex justify-end measured' },
    size: 96,
    minSize: 80,
    maxSize: 200,
    accessorFn: (entry) => entry.freed_bytes,
    sortFn: 'basic',
    sortDescFirst: true,
    cell: ({ row }) => formatBytes(row.original.freed_bytes),
  },
]
