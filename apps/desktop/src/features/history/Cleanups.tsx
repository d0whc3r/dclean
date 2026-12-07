import type { HistoryEntry } from '@dclean/api'
import { buttonVariants } from '@dclean/ui/components/button'
import { Card } from '@dclean/ui/components/card'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@dclean/ui/components/table'
import { Link } from '@tanstack/react-router'

import { PathText } from '@/components/data'
import { formatBytes } from '@/lib/format'

const METHOD: Record<HistoryEntry['method'], string> = {
  trash: 'Moved to Trash',
  delete: 'Deleted',
  command: 'Ran the clean command',
}

const TIME = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' })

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
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>When</TableHead>
            <TableHead>Path</TableHead>
            <TableHead>Action</TableHead>
            <TableHead className="text-right">Freed</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {entries.map((entry) => (
            <TableRow key={`${entry.at} ${entry.path}`}>
              <TableCell className="text-muted-foreground">
                {TIME.format(new Date(entry.at))}
              </TableCell>
              <TableCell className="whitespace-normal">
                <PathText path={entry.path} />
              </TableCell>
              <TableCell>
                {entry.ok ? (
                  METHOD[entry.method]
                ) : (
                  <span className="text-destructive">{METHOD[entry.method]}, failed</span>
                )}
              </TableCell>
              <TableCell className="text-right measured">
                {formatBytes(entry.freed_bytes)}
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </Card>
  )
}
