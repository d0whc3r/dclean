import type { ExclusionEntry } from '@dclean/api'
import { Button } from '@dclean/ui/components/button'
import { Card, CardContent } from '@dclean/ui/components/card'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@dclean/ui/components/table'
import { cn } from '@dclean/ui/lib/utils'
import { ListFilter, ShieldCheck } from 'lucide-react'

import { EmptyState, PathText } from '@/components/data'
import { GONE_CELL, GoneNote } from '@/components/data-table/GoneNote'
import { useKeptRows } from '@/components/data-table/kept-rows'

import { type Change, KIND_LABEL, other, SCOPE, STATE_LABEL } from './exclusions'

interface RowProps {
  busy: boolean
  onEdit: (entry: ExclusionEntry) => void
  onChange: (change: Change) => void
}

/** The saved paths that the filters keep, with Edit, the swap of kind, and Remove. */
export function ExclusionTable({
  entries,
  saved,
  keepKey,
  ...props
}: RowProps & {
  entries: ExclusionEntry[]
  /** Every saved path, also the ones that the filters hide. */
  saved: ExclusionEntry[]
  /** Keeps the rows in place until it changes; see `useKeptRows`. */
  keepKey: string | null
}) {
  const id = (entry: ExclusionEntry) => rowId(entry, saved)
  const { rows, gone } = useKeptRows(entries, id, keepKey)
  return (
    <Card className="p-0">
      <CardContent className="p-0">
        {rows.length === 0 ? (
          <EmptyState
            icon={saved.length === 0 ? ShieldCheck : ListFilter}
            title={
              saved.length === 0 ? 'Nothing is protected or ignored' : 'No path matches the filters'
            }
          >
            {saved.length === 0
              ? 'Add a path above, or use Protect or Ignore in Cleanup.'
              : 'Clear the filters to see every path.'}
          </EmptyState>
        ) : (
          <Rows entries={rows} saved={saved} gone={gone} {...props} />
        )}
      </CardContent>
    </Card>
  )
}

/** The id of a row: its path, so a swap of kind keeps the row. A config can hold a path in both kinds. */
function rowId({ kind, path }: ExclusionEntry, saved: ExclusionEntry[]): string {
  return saved.filter((entry) => entry.path === path).length > 1 ? `${kind} ${path}` : path
}

interface RowsProps extends RowProps {
  entries: readonly ExclusionEntry[]
  saved: ExclusionEntry[]
  gone: ReadonlySet<string>
}

function Rows({ entries, saved, gone, ...props }: RowsProps) {
  return (
    <Table>
      <TableHeader>
        <TableRow>
          <TableHead>Path</TableHead>
          <TableHead>Kind</TableHead>
          <TableHead>Scope</TableHead>
          <TableHead>State</TableHead>
          <TableHead>
            <span className="sr-only">Actions</span>
          </TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {entries.map((entry) => (
          <Row
            key={rowId(entry, saved)}
            entry={entry}
            gone={gone.has(rowId(entry, saved))}
            goneNote={
              saved.some(({ path }) => path === entry.path) ? 'No longer in this list' : 'Removed'
            }
            {...props}
          />
        ))}
      </TableBody>
    </Table>
  )
}

function Row({
  entry,
  gone,
  goneNote,
  busy,
  onEdit,
  onChange,
}: RowProps & { entry: ExclusionEntry; gone: boolean; goneNote: string }) {
  const faded = gone ? GONE_CELL : undefined
  const from = { path: entry.path, kind: entry.kind }
  const swapped = other(entry.kind)
  return (
    <TableRow aria-disabled={gone || undefined}>
      <TableCell className={cn('w-full max-w-0', faded)}>
        <PathText path={entry.path} />
        {entry.covered_by !== null && (
          <p className="text-xs text-muted-foreground">
            Also covered by the protected folder {entry.covered_by}
          </p>
        )}
      </TableCell>
      <TableCell className={faded}>{KIND_LABEL[entry.kind]}</TableCell>
      <TableCell className={cn('text-muted-foreground', faded)}>{SCOPE[entry.kind]}</TableCell>
      <TableCell className={cn(entry.state !== 'present' && 'text-destructive', faded)}>
        {STATE_LABEL[entry.state]}
      </TableCell>
      <TableCell className="relative">
        <div inert={gone} className={cn('flex justify-end gap-1', faded)}>
          <Button variant="ghost" size="sm" disabled={busy} onClick={() => onEdit(entry)}>
            Edit
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            onClick={() => onChange({ from, to: { path: entry.path, kind: swapped } })}
          >
            Make {KIND_LABEL[swapped].toLowerCase()}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy}
            aria-label={`Remove ${entry.path}`}
            onClick={() => onChange({ from, to: null })}
          >
            Remove
          </Button>
        </div>
        {gone && <GoneNote>{goneNote}</GoneNote>}
      </TableCell>
    </TableRow>
  )
}
