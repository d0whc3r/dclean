import type { HistoryEntry } from '@dclean/api'
import { buttonVariants } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { Link } from '@tanstack/react-router'

import { PathText } from '@/components/data'
import { DataTable } from '@/components/data-table/DataTable'
import type { DataColumn } from '@/components/data-table/features'
import { TableToolbar } from '@/components/data-table/TableToolbar'
import { useDataTable } from '@/components/data-table/useDataTable'
import { formatBytes } from '@/lib/format'

const METHOD: Record<HistoryEntry['method'], string> = {
  trash: 'Moved to Trash',
  delete: 'Deleted',
  command: 'Ran the clean command',
}

const TIME = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' })

const COLUMNS: DataColumn<HistoryEntry>[] = [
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
    cell: ({ row }) => <PathText path={row.original.path} />,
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
    cell: ({ row }) =>
      row.original.ok ? (
        METHOD[row.original.method]
      ) : (
        <span className="text-destructive">{METHOD[row.original.method]}, failed</span>
      ),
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

const SORT_BY_TIME = [{ id: 'when', desc: true }]

function CleanupsTable({ entries }: { entries: HistoryEntry[] }) {
  'use no memo'
  const model = useDataTable({
    id: 'history',
    rows: entries,
    columns: COLUMNS,
    getRowId: (entry) => `${entry.at} ${entry.path}`,
    initialSort: SORT_BY_TIME,
  })
  return (
    <Card className="grid gap-3 p-4">
      <TableToolbar model={model} label="Filter by path or action" />
      <DataTable label="Cleanups" model={model} rowHeight={44} />
    </Card>
  )
}

/** The table of the recorded cleanups, or a link to Cleanup when there is none. */
export function Cleanups({ entries }: { entries: HistoryEntry[] }) {
  if (entries.length === 0) {
    return (
      <Card className="grid justify-items-start gap-3 p-4">
        <h2 className="text-lg">No cleanups yet</h2>
        <p className="text-muted-foreground">
          Items you clean appear here with the space they freed.
        </p>
        <Link to="/cleanup" className={buttonVariants({ variant: 'default' })}>
          Go to cleanup
        </Link>
      </Card>
    )
  }
  return <CleanupsTable entries={entries} />
}
