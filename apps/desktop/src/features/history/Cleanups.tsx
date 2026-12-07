import type { HistoryEntry } from '@dclean/api'
import { buttonVariants } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import { Link } from '@tanstack/react-router'

import { PathText } from '@/components/data'
import type { DataColumn } from '@/components/data-table/columns'
import { DataTable } from '@/components/data-table/DataTable'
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
    width: '11rem',
    minWidth: 176,
    className: 'text-muted-foreground',
    sortValue: (entry) => Date.parse(entry.at),
    cell: (entry) => TIME.format(new Date(entry.at)),
  },
  {
    id: 'path',
    header: 'Path',
    width: 'minmax(10rem,1fr)',
    minWidth: 160,
    cell: (entry) => <PathText path={entry.path} />,
  },
  {
    id: 'action',
    header: 'Action',
    width: 'minmax(8rem,12rem)',
    minWidth: 128,
    priority: 1,
    cell: (entry) =>
      entry.ok ? (
        METHOD[entry.method]
      ) : (
        <span className="text-destructive">{METHOD[entry.method]}, failed</span>
      ),
  },
  {
    id: 'freed',
    header: 'Freed',
    width: '6rem',
    minWidth: 96,
    className: 'flex justify-end measured',
    sortValue: (entry) => entry.freed_bytes,
    cell: (entry) => formatBytes(entry.freed_bytes),
  },
]

/** The table of the cleanups of this session, or a link to Cleanup when there is none. */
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
  return (
    <Card className="p-4">
      <DataTable
        label="Cleanups"
        rows={entries}
        columns={COLUMNS}
        getRowId={(entry) => `${entry.at} ${entry.path}`}
        rowHeight={44}
      />
    </Card>
  )
}
